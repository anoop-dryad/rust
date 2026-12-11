use crossbeam_channel::{Receiver, Sender, after, bounded, select};
use std::thread;
use std::thread::JoinHandle;
use std::time::Duration;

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
            loop {
                select! {
                    recv(receiver) -> msg => match msg{
                        Ok(Task { id: job_id, job })=> {
                            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                            match result {
                                Ok(()) => println!("worker {id} ran job {job_id}"),
                                Err(_) => eprintln!("worker {id}: job {job_id} panicked — continuing"),
                            }
                        }
                        Err(_)=> break,
                    },
                    recv(after(Duration::from_secs(2)))->_=>{
                        println!("worker {id}: idle 2s, still waiting");
                        // NO break — a fixed pool keeps the worker alive
                    }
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
