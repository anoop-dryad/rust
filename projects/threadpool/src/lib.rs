use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::thread::JoinHandle;

type Job = Box<dyn FnOnce() + Send + 'static>;

struct Task {
    id: usize,
    job: Job,
}
pub struct ThreadPool {
    workers: Vec<Worker>,
    sender: Option<mpsc::SyncSender<Task>>,
}
struct Worker {
    id: usize,
    thread: Option<JoinHandle<()>>,
}

impl ThreadPool {
    pub fn new(size: usize) -> Self {
        Self::with_bound(size, size * 2) //defaulted to double the no:of workers
    }

    pub fn with_bound(size: usize, bound: usize) -> Self {
        let (sender, receiver) = mpsc::sync_channel(bound);
        let receiver: Arc<Mutex<mpsc::Receiver<Task>>> = Arc::new(Mutex::new(receiver));
        let mut workers: Vec<Worker> = Vec::with_capacity(size);

        for id in 0..size {
            workers.push(Worker::new(id, Arc::clone(&receiver)));
        }

        ThreadPool {
            workers,
            sender: Some(sender),
        }
    }

    pub fn execute<F>(&self, job_id: usize, f: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let task = Task {
            id: job_id,
            job: Box::new(f),
        };
        self.sender.as_ref().unwrap().send(task).unwrap();
    }
}

impl Worker {
    pub fn new(id: usize, receiver: Arc<Mutex<mpsc::Receiver<Task>>>) -> Self {
        let thread = thread::spawn(move || {
            loop {
                let message = receiver.lock().unwrap().recv();
                match message {
                    Ok(Task { id: job_id, job }) => {
                        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                        match result {
                            Ok(()) => println!("worker {id} ran job {job_id}"),
                            Err(_) => eprintln!("worker {id}: job {job_id} panicked — continuing"),
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        Worker {
            id,
            thread: Some(thread),
        }
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        drop(self.sender.take());
        for worker in &mut self.workers {
            if let Some(thread) = worker.thread.take() {
                println!("shutting down worker {}", worker.id);
                thread.join().unwrap();
            }
        }
    }
}
