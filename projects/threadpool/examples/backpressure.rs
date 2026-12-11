use std::{
    thread,
    time::{Duration, Instant},
};
use threadpool::ThreadPool;

fn main() {
    let pool = ThreadPool::with_bound(2, 2);
    let start = Instant::now();

    for i in 0..=10 {
        println!("[{:>5?}] submitting job {i}", start.elapsed());
        pool.execute(i, move || {
            thread::sleep(Duration::from_millis(500));
        });
        println!("[{:>5?}] submitted  job {i}", start.elapsed());
    }
}
