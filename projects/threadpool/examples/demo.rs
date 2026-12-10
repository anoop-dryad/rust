use threadpool::ThreadPool;

// cargo run --example demo
fn main() {
    let pool = ThreadPool::new(4);
    for i in 0..8 {
        pool.execute(i, move || {});
    }
}
