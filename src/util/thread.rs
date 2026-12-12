use crate::{util::ResultExt, world::ChunkPos};
use crossbeam::channel::{Receiver, Sender, unbounded};
use std::{
    collections::{HashMap, HashSet},
    fmt::Debug,
    hash::Hash,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
    thread::{self, JoinHandle, available_parallelism},
};
use tracing::{error, warn};

pub const MAX_TASKS_IN_FLIGHT: usize = 16;

type Task<K, V> = Box<dyn FnOnce(K) -> V + Send + 'static>;

pub struct ThreadPool<K: Copy + Debug + Eq + Hash + Send + 'static, V: Send + 'static> {
    task_queue: HashMap<K, Task<K, V>>,
    pending_tasks: HashSet<K>,
    cancelled_tasks: HashSet<K>,
    task_tx: Sender<(K, Task<K, V>)>,
    done_rx: Receiver<(K, V)>,
    workers: Vec<JoinHandle<()>>,
}

impl<K: Copy + Debug + Eq + Hash + Send + 'static, V: Send + 'static> Default for ThreadPool<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Copy + Debug + Eq + Hash + Send + 'static, V: Send + 'static> ThreadPool<K, V> {
    #[must_use]
    pub fn new() -> Self {
        let (task_tx, task_rx) = unbounded::<(K, Task<K, V>)>();
        let (done_tx, done_rx) = unbounded::<(K, V)>();

        let workers: Vec<JoinHandle<()>> = (0..available_parallelism()
            .unwrap_or_abort("Genuinely what.")
            .get())
            .map(|i| {
                let task_rx = task_rx.clone();
                let done_tx = done_tx.clone();
                thread::Builder::new()
                    .name(format!("Worker thread [{i}]"))
                    .spawn(move || {
                        for (key, task) in task_rx {
                            let result = catch_unwind(AssertUnwindSafe(|| task(key)));
                            if let Ok(res) = result {
                                if done_tx.send((key, res)).is_err() {
                                    break;
                                }
                                continue;
                            }
                            error!("[Worker {i}] Task for {key:?} panicked!");
                        }
                        warn!("[Worker {i}] Shutting down..");
                    })
                    .unwrap_or_abort("Failed to create worker thread! Blame the os i think")
            })
            .collect();

        Self {
            task_queue: HashMap::default(),
            pending_tasks: HashSet::default(),
            cancelled_tasks: HashSet::default(),
            task_tx,
            done_rx,
            workers,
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

    // take some amount of chunk positions from the load queue and spawn threads for them
    pub fn create_data_threads(&mut self, center: ChunkPos) {
        let remaining_threads = MAX_TASKS_IN_FLIGHT.saturating_sub(self.pending_tasks.len());
        let mut positions: Vec<K> = self
            .task_queue
            .keys()
            .filter(|pos| !self.pending_tasks.contains(pos))
            .copied()
            .collect();

        //let dist = |key: &K| p.0.distance_squared(center.0);
        if positions.len() > remaining_threads {
            //positions.select_nth_unstable_by_key(remaining_threads, dist);
            positions.truncate(remaining_threads);
        }

        for pos in positions {
            let Some(f) = self.task_queue.remove(&pos) else {
                continue;
            };
            self.cancelled_tasks.remove(&pos);
            self.pending_tasks.insert(pos);
            let _ = self.task_tx.send((pos, f));
        }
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

impl<K: Copy + Debug + Eq + Hash + Send + 'static, V: Send + 'static> Drop for ThreadPool<K, V> {
    fn drop(&mut self) {
        let (dummy_tx, _) = unbounded();
        drop(std::mem::replace(&mut self.task_tx, dummy_tx));

        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}
