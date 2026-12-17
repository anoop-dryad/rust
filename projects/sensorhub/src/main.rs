use tokio::sync::mpsc::{Receiver, Sender};
use tokio::sync::watch::Receiver as WatchReciever;
use tokio::time::{Duration, sleep};
#[derive(Debug)]
#[allow(dead_code)]
struct Reading {
    sensor_id: usize,
    value: f64,
}

async fn sensor(id: usize, tx: Sender<Reading>) {
    loop {
        sleep(Duration::from_millis(300)).await;
        let sensor_data = id.pow(2) as f64 + 28.8876;
        let sensor_reading = Reading {
            sensor_id: id,
            value: sensor_data,
        };
        if tx.send(sensor_reading).await.is_err() {
            break; // channel closed (service shutting down) → stop cleanly
        };
    }
}

/// Consumes sensor readings and emits per-window statistics.
///
/// Multiplexes two events with `select!`: each incoming reading is
/// tallied into the current 1-second tumbling window, and each interval
/// tick prints that window's count + average, then resets it. When all
/// senders drop (`recv` returns `None`), it emits one final window and stops.
async fn aggregate(mut rx: Receiver<Reading>, mut shutdown: WatchReciever<bool>) {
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
                        emit_window(readings_in_window, window_sum);
                        break;
                    }
                }
            },
            _ = interval.tick()=>{
                // the alarm rang → ANNOUNCE this window, THEN reset both
                emit_window(readings_in_window, window_sum);
                window_sum=0.0;
                readings_in_window=0;

            }
            _ = shutdown.changed()=>{
                println!("\nshutdown requested — draining in-flight readings…");
                rx.close();
            }

        }
    }
}

fn emit_window(count: usize, sum: f64) {
    let avg = if count > 0 { sum / count as f64 } else { 0.0 };
    println!("window: {count} readings, avg {avg:.2}");
}

#[tokio::main]
async fn main() {
    let (tx, rx) = tokio::sync::mpsc::channel::<Reading>(100);
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let mut handlers = Vec::new();
    for id in 1..=10 {
        let tx = tx.clone();
        handlers.push(tokio::spawn(sensor(id, tx)));
    }

    drop(tx);
    let agg = tokio::spawn(aggregate(rx, shutdown_rx));

    tokio::signal::ctrl_c().await.unwrap();
    shutdown_tx.send(true).unwrap();

    agg.await.unwrap();

    for handle in handlers {
        handle.await.unwrap();
    }
}
