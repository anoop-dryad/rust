use crossbeam_channel::{Receiver, Sender, bounded};
use std::thread;
use std::thread::JoinHandle;

type Job = Box<dyn FnOnce() + Send + 'static>;

struct Task {
    id: usize,
    job: Job,
}
pub struct ThreadPool {
    workers: Vec<Worker>,
    sender: Option<Sender<Task>>,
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
        let (sender, receiver) = bounded(bound);
        let mut workers: Vec<Worker> = Vec::with_capacity(size);

        for id in 0..size {
            workers.push(Worker::new(id, receiver.clone()));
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
    pub fn new(id: usize, receiver: Receiver<Task>) -> Self {
        let thread = thread::spawn(move || {
            while let Ok(Task { id: job_id, job }) = receiver.recv() {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                match result {
                    Ok(()) => println!("worker {id} ran job {job_id}"),
                    Err(_) => eprintln!("worker {id}: job {job_id} panicked — continuing"),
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
