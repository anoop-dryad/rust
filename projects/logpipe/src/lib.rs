use crossbeam_channel::{Receiver, Sender, bounded};
use std::{collections::HashMap, thread};

#[derive(Debug)]
pub struct Event {
    pub source: String,
    pub event_type: String,
    pub message: String,
}

#[derive(Debug)]
pub struct Summary {
    pub total: usize,
    pub by_type: HashMap<String, usize>,
    pub malformed: usize,
}

enum Processed {
    Event(Event),
    Malformed,
}

fn source(lines: Vec<String>, tx: Sender<String>) {
    for line in lines {
        tx.send(line).unwrap();
    }
}

fn worker(rx_a: Receiver<String>, tx_b: Sender<Processed>) {
    for raw in rx_a {
        match parse_event(raw) {
            Some(event) => {
                if event.event_type != "INFO" {
                    tx_b.send(Processed::Event(event)).unwrap();
                }
            }
            None => {
                tx_b.send(Processed::Malformed).unwrap();
            }
        }
    }
}

fn parse_event(raw_event: String) -> Option<Event> {
    let mut parts = raw_event.split_whitespace();
    let source = parts.next()?;
    let level = parts.next()?;
    let message = parts.collect::<Vec<_>>().join(" ");

    Some(Event {
        source: source.to_string(),
        event_type: level.to_string(),
        message,
    })
}

fn aggregate(rx_b: Receiver<Processed>) -> Summary {
    let mut by_type: HashMap<String, usize> = HashMap::new();
    let mut total = 0;
    let mut malformed = 0;
    for event in rx_b {
        match event {
            Processed::Event(data) => {
                *by_type.entry(data.event_type).or_insert(0) += 1;
                total += 1;
            }
            Processed::Malformed => malformed += 1,
        }
    }

    Summary {
        total,
        by_type,
        malformed,
    }
}

pub fn run(sources: Vec<Vec<String>>) -> Summary {
    let (tx_a, rx_a) = bounded(100);
    let (tx_b, rx_b) = bounded(100);
    let mut join_handles = Vec::new();
    for lines in sources {
        let tx_a = tx_a.clone();
        thread::spawn(move || {
            source(lines, tx_a);
        });
    }

    drop(tx_a);

    for _ in 0..4 {
        let rx_a = rx_a.clone();
        let tx_b = tx_b.clone();
        join_handles.push(thread::spawn(move || worker(rx_a, tx_b)));
    }

    drop(rx_a);
    drop(tx_b);

    // 1. DRAIN first
    let summary = aggregate(rx_b);

    // 2. THEN join
    for handle in join_handles {
        handle.join().expect("worker thread panicked");
    }

    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_info_and_parses() {
        let out = run(vec![
            vec![
                "web-01 ERROR disk full".to_string(),
                "db-02 INFO healthy".to_string(), // dropped
                "oops".to_string(),               // malformed
            ],
            vec![
                "web-01 WARN high load".to_string(),
                "db-02 INFO still fine".to_string(), // dropped
                "cache-1 ERROR evicted".to_string(),
            ],
        ]);
        assert_eq!(out.total, 3); // 5 lines in, 2 INFO filtered, 3 survive
        assert_eq!(out.by_type.get("ERROR"), Some(&2));
        assert_eq!(out.malformed, 1);
    }

    #[test]
    fn join_turns_a_panic_into_err() {
        let handle = thread::spawn(|| panic!("boom"));

        let result = match handle.join() {
            Ok(_) => "All good",
            Err(_) => "worker panicked",
        };
        assert_eq!(result, "worker panicked"); // the panic came back as Err, not a crash
    }
}
