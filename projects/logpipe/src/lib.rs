use crossbeam_channel::{Receiver, Sender, unbounded};
use std::thread;

#[derive(Debug)]
pub struct Event {
    pub source: String,
    pub event_type: String,
    pub message: String,
}

fn source(lines: Vec<String>, tx: Sender<String>) {
    for line in lines {
        tx.send(line).unwrap();
    }
}

fn worker(rx_a: Receiver<String>, tx_b: Sender<Event>) {
    for raw in rx_a {
        if let Some(event) = parse_event(raw) {
            tx_b.send(event).unwrap();
        }
    }
}

fn parse_event(raw_event: String) -> Option<Event> {
    let mut parts = raw_event.split_whitespace();
    let source = parts.next()?;
    let level = parts.next()?;
    let message = parts.collect::<Vec<_>>().join(" ");
    if level == "INFO" {
        return None;
    }

    Some(Event {
        source: source.to_string(),
        event_type: level.to_string(),
        message,
    })
}

fn aggregate(rx: Receiver<Event>) -> Vec<Event> {
    let mut event_list: Vec<Event> = vec![];
    for event in rx {
        event_list.push(event);
    }
    event_list
}

pub fn run(sources: Vec<Vec<String>>) -> Vec<Event> {
    let (tx_a, rx_a) = unbounded();
    let (tx_b, rx_b) = unbounded();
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
        thread::spawn(move || worker(rx_a, tx_b));
    }

    drop(rx_a);
    drop(tx_b);

    aggregate(rx_b)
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
            ],
            vec![
                "web-01 WARN high load".to_string(),
                "db-02 INFO still fine".to_string(), // dropped
                "cache-1 ERROR evicted".to_string(),
            ],
        ]);
        assert_eq!(out.len(), 3); // 5 lines in, 2 INFO filtered, 3 survive
    }
}
