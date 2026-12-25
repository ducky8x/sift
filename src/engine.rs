use crate::filter::{Filter, Hit};
use crate::search::{Shared, Worker};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Effort {
    Low,
    Medium,
    High,
}

impl Effort {
    pub fn threads(&self) -> usize {
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        match self {
            Effort::Low => (cores / 4).max(1),
            Effort::Medium => (cores / 2).max(1),
            Effort::High => cores,
        }
    }
}

pub struct Engine {
    pub shared: Arc<Shared>,
    pub began: Instant,
    workers: Vec<JoinHandle<()>>,
}

impl Engine {
    pub fn start(filter: Filter, effort: Effort, kept: Vec<Hit>) -> Self {
        let mut random = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        let shared = Arc::new(Shared::new(filter));
        shared.restore(kept);
        let workers = (0..effort.threads())
            .map(|_| {
                let shared = shared.clone();
                let own = crate::rng::split_mix(&mut random);
                std::thread::spawn(move || {
                    yield_to_everyone(effort);
                    Worker::new(&shared, own).run();
                })
            })
            .collect();
        Engine { shared, began: Instant::now(), workers }
    }

    pub fn stop(&mut self) {
        self.shared.finish();
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(target_os = "macos")]
fn yield_to_everyone(effort: Effort) {
    let class = if effort == Effort::Low { libc::qos_class_t::QOS_CLASS_UTILITY } else { libc::qos_class_t::QOS_CLASS_DEFAULT };
    unsafe {
        libc::pthread_set_qos_class_self_np(class, 0);
    }
}

#[cfg(windows)]
fn yield_to_everyone(_: Effort) {
    unsafe extern "system" {
        fn GetCurrentThread() -> isize;
        fn SetThreadPriority(thread: isize, priority: i32) -> i32;
    }
    unsafe {
        SetThreadPriority(GetCurrentThread(), -15);
    }
}

#[cfg(target_os = "linux")]
fn yield_to_everyone(_: Effort) {
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 19);
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn yield_to_everyone(_: Effort) {}
