use crossbeam_channel::{Receiver, Sender, unbounded};
use std::thread;

#[derive(Debug)]
pub struct Summary {
    pub total: usize,
}

fn source(lines: Vec<String>, tx: Sender<String>) {
    for line in lines {
        tx.send(line).unwrap();
    }
}

fn aggregate(rx: Receiver<String>) -> Summary {
    let mut count = 0;
    for _ in rx {
        count += 1;
    }
    Summary { total: count }
}

pub fn run(sources: Vec<Vec<String>>) -> Summary {
    let (tx, rx) = unbounded();
    for lines in sources {
        let tx = tx.clone();
        thread::spawn(move || {
            source(lines, tx);
        });
    }

    drop(tx);

    aggregate(rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_run() {
        assert_eq!(
            run(vec![
                vec![
                    "Anoop".to_string(),
                    "Manasa".to_string(),
                    "Ishaan".to_string()
                ],
                vec!["Akhil".to_string(), "Chaithra".to_string()]
            ])
            .total,
            5
        )
    }
}
