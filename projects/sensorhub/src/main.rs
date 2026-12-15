use tokio::time::{Duration, sleep};

async fn sensor(id: usize) {
    for reading in 1..=3 {
        sleep(Duration::from_millis(100)).await;
        println!("sensor {id}: reading {reading}");
    }
}

#[tokio::main]
async fn main() {
    let handler1 = tokio::spawn(sensor(1));
    let handler2 = tokio::spawn(sensor(2));

    handler1.await.unwrap();
    handler2.await.unwrap();
}
