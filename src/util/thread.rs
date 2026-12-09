use std::{
    collections::{HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
    thread::{self, JoinHandle, available_parallelism},
};

use crossbeam::channel::{Receiver, Sender, unbounded};
use tracing::{error, warn};

use crate::{util::ResultExt, world::ChunkPos};

pub const MAX_TASKS_IN_FLIGHT: usize = 16;

type Task<T> = Box<dyn FnOnce(ChunkPos) -> T + Send + 'static>;

pub struct ThreadPool<T: Send + 'static> {
    task_queue: HashMap<ChunkPos, Task<T>>,
    pending_tasks: HashSet<ChunkPos>,
    cancelled_tasks: HashSet<ChunkPos>,
    task_tx: Sender<(ChunkPos, Task<T>)>,
    done_rx: Receiver<(ChunkPos, T)>,
    workers: Vec<JoinHandle<()>>,
}

impl<T: Send + 'static> Default for ThreadPool<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Send + 'static> ThreadPool<T> {
    #[must_use]
    pub fn new() -> Self {
        let (task_tx, task_rx) = unbounded::<(ChunkPos, Task<T>)>();
        let (done_tx, done_rx) = unbounded::<(ChunkPos, T)>();

        let workers: Vec<JoinHandle<()>> = (0..available_parallelism()
            .unwrap_or_abort("Genuinely what.")
            .get())
            .map(|i| {
                let task_rx = task_rx.clone();
                let done_tx = done_tx.clone();
                thread::Builder::new()
                    .name(format!("Worker thread [{i}]"))
                    .spawn(move || {
                        for (pos, task) in task_rx {
                            let result = catch_unwind(AssertUnwindSafe(|| task(pos)));
                            if let Ok(res) = result {
                                if done_tx.send((pos, res)).is_err() {
                                    break;
                                }
                                continue;
                            }
                            error!("[Worker {i}] Task for {pos:?} panicked!");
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

    pub fn queue<F: FnOnce(ChunkPos) -> T + Send + 'static>(&mut self, pos: ChunkPos, f: F) {
        self.task_queue.insert(pos, Box::new(f));
    }

    pub fn deque(&mut self, pos: ChunkPos) {
        self.task_queue.remove_entry(&pos);
        if self.pending_tasks.contains(&pos) {
            self.cancelled_tasks.insert(pos);
        }
    }

    #[must_use]
    pub fn is_pending(&self, pos: &ChunkPos) -> bool {
        self.task_queue.contains_key(pos)
            || (self.pending_tasks.contains(pos) && !self.cancelled_tasks.contains(pos))
    }

    // take some amount of chunk positions from the load queue and spawn threads for them
    pub fn create_data_threads(&mut self, center: ChunkPos) {
        let remaining_threads = MAX_TASKS_IN_FLIGHT.saturating_sub(self.pending_tasks.len());
        let mut positions: Vec<ChunkPos> = self
            .task_queue
            .keys()
            .filter(|pos| !self.pending_tasks.contains(pos))
            .copied()
            .collect();

        let dist = |p: &ChunkPos| p.0.distance_squared(center.0);
        if positions.len() > remaining_threads {
            positions.select_nth_unstable_by_key(remaining_threads, dist);
            positions.truncate(remaining_threads);
        }

        for pos in positions {
            let Some(f) = self.task_queue.remove(&pos) else {
                continue;
            };
            self.cancelled_tasks.remove(&pos);
            self.pending_tasks.insert(pos);
            let _ = self.task_tx.send((pos, Box::new(move |pos| f(pos))));
        }
    }

    // poll the active threads and return the results of the finished ones
    pub fn poll_data_threads(&mut self) -> HashMap<ChunkPos, Arc<T>> {
        self.done_rx
            .try_iter()
            .filter_map(|(pos, result)| {
                self.pending_tasks.remove(&pos);
                if self.cancelled_tasks.remove(&pos) {
                    return None;
                }
                Some((pos, Arc::new(result)))
            })
            .collect()
    }
}

impl<T: Send + 'static> Drop for ThreadPool<T> {
    fn drop(&mut self) {
        let (dummy_tx, _) = unbounded();
        drop(std::mem::replace(&mut self.task_tx, dummy_tx));

        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}
