use std::thread;
fn main() {
    let list: Vec<i32> = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
    let thread_handle = thread::spawn(|| {
        for i in list {
            println!("spawned thread : {i}");
        }
    });

    let next_handle = thread::spawn(|| {
        let list: Vec<i32> = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
        list.iter().sum::<i32>()
    });

    thread_handle.join().unwrap();
    println!("{}", next_handle.join().unwrap());
}
