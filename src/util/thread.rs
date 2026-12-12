use crate::world::ChunkPos;
use crossbeam::channel::{Receiver, Sender, unbounded};
use std::{
    collections::{HashMap, HashSet},
    fmt::Debug,
    hash::Hash,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};
use tracing::error;

pub const MAX_TASKS_IN_FLIGHT: usize = 16;

type Task<K, V> = Box<dyn FnOnce(K) -> V + Send + 'static>;

pub struct ThreadPool<K: Copy + Debug + Eq + Hash + Send + 'static, V: Send + 'static> {
    task_queue: HashMap<K, Task<K, V>>,
    pending_tasks: HashSet<K>,
    cancelled_tasks: HashSet<K>,
    done_tx: Sender<(K, V)>,
    done_rx: Receiver<(K, V)>,
}

impl<K: Copy + Debug + Eq + Hash + Send + 'static, V: Send + 'static> Default for ThreadPool<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Copy + Debug + Eq + Hash + Send + 'static, V: Send + 'static> ThreadPool<K, V> {
    #[must_use]
    pub fn new() -> Self {
        let (done_tx, done_rx) = unbounded::<(K, V)>();
        Self {
            task_queue: HashMap::default(),
            pending_tasks: HashSet::default(),
            cancelled_tasks: HashSet::default(),
            done_tx,
            done_rx,
        }
    }

    pub fn queue<F: FnOnce(K) -> V + Send + 'static>(&mut self, key: K, f: F) {
        self.task_queue.insert(key, Box::new(f));
    }

    pub fn deque(&mut self, key: K) {
        self.task_queue.remove_entry(&key);
        if self.pending_tasks.contains(&key) {
            self.cancelled_tasks.insert(key);
        }
    }

    #[must_use]
    pub fn is_pending(&self, key: &K) -> bool {
        self.task_queue.contains_key(key)
            || (self.pending_tasks.contains(key) && !self.cancelled_tasks.contains(key))
    }

    // poll the active threads and return the results of the finished ones
    pub fn poll_data_threads(&mut self) -> HashMap<K, Arc<V>> {
        self.done_rx
            .try_iter()
            .filter_map(|(key, result)| {
                self.pending_tasks.remove(&key);
                if self.cancelled_tasks.remove(&key) {
                    return None;
                }
                Some((key, Arc::new(result)))
            })
            .collect()
    }
}

impl<V: Send + 'static> ThreadPool<ChunkPos, V> {
    // take some amount of chunk positions from the load queue and spawn threads for them
    pub fn create_data_threads(&mut self, center: ChunkPos) {
        let remaining_threads = MAX_TASKS_IN_FLIGHT.saturating_sub(self.pending_tasks.len());
        if remaining_threads == 0 {
            return;
        }
        let mut positions: Vec<ChunkPos> = self
            .task_queue
            .keys()
            .filter(|pos| !self.pending_tasks.contains(pos))
            .copied()
            .collect();

        if positions.len() > remaining_threads {
            positions
                .select_nth_unstable_by_key(remaining_threads, |p| p.0.distance_squared(center.0));
            positions.truncate(remaining_threads);
        }

        for pos in positions {
            let Some(f) = self.task_queue.remove(&pos) else {
                continue;
            };
            self.cancelled_tasks.remove(&pos);
            self.pending_tasks.insert(pos);
            let done_tx = self.done_tx.clone();
            rayon::spawn(move || {
                if let Ok(res) = catch_unwind(AssertUnwindSafe(|| f(pos))) {
                    let _ = done_tx.send((pos, res));
                } else {
                    error!("Task for {pos:?} panicked!");
                }
            });
        }
    }
}
