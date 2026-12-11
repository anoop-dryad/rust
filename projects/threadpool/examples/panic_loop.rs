use threadpool::ThreadPool;

// cargo run --example panic_loop
fn main() {
    let pool = ThreadPool::new(1);
    for i in 0..=5 {
        pool.execute(i, move || {
            if i == 0 {
                panic!("boom in job 3");
            }
            println!("job {i} did work");
        });
    }
}
