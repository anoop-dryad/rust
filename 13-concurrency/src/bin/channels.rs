use std::sync::mpsc;
use std::thread;
fn main() {
    single_producer();
    multiple_producer();
}

fn single_producer() {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        tx.send("Helloword!!!").unwrap();
    });

    let receiver = rx.recv().unwrap();
    println!("received value ==> {receiver}");
}

fn multiple_producer() {
    let (tx, rx) = mpsc::channel();
    for i in 1..10 {
        let cloned_tx = tx.clone();
        thread::spawn(move || {
            cloned_tx.send(i * 10).unwrap();
        });
    }

    drop(tx);

    for rceiver in rx {
        println!("{}", rceiver)
    }
}
