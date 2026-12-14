use std::thread;

fn main() {
    let h = thread::spawn(|| {
        panic!("boom"); // this thread dies here
    });

    match h.join() {
        // main asks: how did it end?
        Ok(_) => println!("finished cleanly"),
        Err(_) => println!("that thread panicked"), // <-- we find out HERE
    }

    println!("main is still alive"); // proves the panic never reached main on its own
}
