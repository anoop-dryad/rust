use std::{
    sync::{Arc, Mutex},
    thread,
};

#[allow(unused)]
fn main() {
    for_threads_reading_shared_data();
    for_mutating_data_in_thread_safe();
    for_threads_mutating_shared_data();
}

#[allow(unused)]
fn for_mutating_data_in_thread_safe() {
    let data = Mutex::new(String::from("Anoop"));
    {
        let mut to_update = data.lock().unwrap();
        to_update.push_str(" KS");
    }

    println!("updated string : {:?}", data.lock().unwrap());
}

#[allow(unused)]
fn for_threads_reading_shared_data() {
    let list = Arc::new(vec![1, 2, 3, 4, 5, 6, 7, 8, 9]);
    let mut handles = vec![];

    for i in 0..10 {
        let cloned_list = Arc::clone(&list);
        let handle = thread::spawn(move || println!("thread {i} sees the {:?}", cloned_list));
        handles.push(handle);
    }

    for h in handles {
        h.join().unwrap()
    }
}

#[allow(unused)]
fn for_threads_mutating_shared_data() {
    let counter = Arc::new(Mutex::new(0));
    let mut handles = vec![];

    for i in 0..10 {
        let counter = Arc::clone(&counter);
        let handle = thread::spawn(move || {
            let mut num = counter.lock().unwrap();
            *num += 1;
            println!("thread {i} incremented the counter to {num}");
        });
        handles.push(handle);
    }

    for h in handles {
        h.join().unwrap();
    }

    println!("final count: {}", *counter.lock().unwrap());
}
