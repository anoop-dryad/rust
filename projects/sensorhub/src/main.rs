use tokio::sync::mpsc::{Receiver, Sender};
use tokio::time::{Duration, sleep};
#[derive(Debug)]
struct Reading {
    sensor_id: usize,
    value: f64,
}

async fn sensor(id: usize, tx: Sender<Reading>) {
    sleep(Duration::from_millis(100)).await;
    let sensor_data = id.pow(2) as f64 + 28.8876;
    let sensor_reading = Reading {
        sensor_id: id,
        value: sensor_data,
    };
    tx.send(sensor_reading).await.unwrap();
}

async fn aggregate(mut rx: Receiver<Reading>) -> usize {
    let mut count = 0;
    while let Some(reading) = rx.recv().await {
        count += 1;
        println!("sensor {} -> {}", reading.sensor_id, reading.value);
    }
    count
}

#[tokio::main]
async fn main() {
    let (tx, rx) = tokio::sync::mpsc::channel::<Reading>(100);
    let mut handlers = Vec::new();
    for id in 1..=10 {
        let tx = tx.clone();
        handlers.push(tokio::spawn(sensor(id, tx)));
    }

    drop(tx);
    let total: usize = aggregate(rx).await;
    for handle in handlers {
        handle.await.unwrap();
    }
    println!("total no:of sensor reading: {total}");
}
