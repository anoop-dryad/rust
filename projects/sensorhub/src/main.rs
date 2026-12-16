use tokio::sync::mpsc::{Receiver, Sender};
use tokio::time::{Duration, sleep};
#[derive(Debug)]
#[allow(dead_code)]
struct Reading {
    sensor_id: usize,
    value: f64,
}

async fn sensor(id: usize, tx: Sender<Reading>) {
    for _ in 1..=10 {
        sleep(Duration::from_millis(300)).await;
        let sensor_data = id.pow(2) as f64 + 28.8876;
        let sensor_reading = Reading {
            sensor_id: id,
            value: sensor_data,
        };
        tx.send(sensor_reading).await.unwrap();
    }
}

/// Consumes sensor readings and emits per-window statistics.
///
/// Multiplexes two events with `select!`: each incoming reading is
/// tallied into the current 1-second tumbling window, and each interval
/// tick prints that window's count + average, then resets it. When all
/// senders drop (`recv` returns `None`), it emits one final window and stops.
async fn aggregate(mut rx: Receiver<Reading>) {
    let mut interval = tokio::time::interval(Duration::from_secs(1));
    let mut readings_in_window = 0usize;
    let mut window_sum = 0.0;

    loop {
        tokio::select! {
            maybe = rx.recv()=>{
                match maybe{
                    Some(reading)=>{
                        readings_in_window += 1;
                        window_sum+= reading.value;
                    }
                    None=>{
                        // sensors all done → announce final window, then stop
                        let avg = if readings_in_window > 0 { window_sum / readings_in_window as f64 } else { 0.0 };
                        println!("window: {readings_in_window} readings, avg {avg:.2}");
                        break;
                    }
                }
            },
            _ = interval.tick()=>{
                // the alarm rang → ANNOUNCE this window, THEN reset both
                let avg = if readings_in_window > 0 { window_sum / readings_in_window as f64 } else { 0.0 };
                println!("window: {readings_in_window} readings, avg {avg:.2}");

                window_sum=0.0;
                readings_in_window=0;

            }

        }
    }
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
    aggregate(rx).await;
    for handle in handlers {
        handle.await.unwrap();
    }
}
