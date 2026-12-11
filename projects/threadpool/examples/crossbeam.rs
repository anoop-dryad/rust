use std::{thread, time::Duration};

use threadpool::ThreadPool;

fn main() {
    let threadpool = ThreadPool::new(2);
    for i in 0..5 {
        threadpool.execute(i, move || {
            println!("job {i} completed");
        });
        thread::sleep(Duration::from_secs(10));
    }
}
