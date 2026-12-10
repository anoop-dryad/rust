use threadpool::ThreadPool;

// cargo run -p threadpool
fn main() {
    let pool = ThreadPool::new(4);
    for i in 0..8 {
        pool.execute(i, move || {});
    }
}
