use threadpool::ThreadPool;

// cargo run --example demo
fn main() {
    let pool = ThreadPool::new(4);
    for i in 0..8 {
        pool.execute(move || println!("job {i} ran"));
    }
    std::thread::sleep(std::time::Duration::from_secs(1));
}
