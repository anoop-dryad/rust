use std::env;

fn main() {
    let input: Vec<String> = env::args().collect();
    let num: u32 = match input.get(1) {
        Some(n) => match n.parse() {
            Ok(val) => val,
            Err(e) => {
                eprintln!("Number parse exception : {e}");
                return;
            }
        },
        None => {
            eprintln!("Invalid number");
            return;
        }
    };

    if is_armstrong(num) {
        println!("{num} is armstrong");
    } else {
        println!("{num} is not armstrong");
    }
}

fn is_armstrong(num: u32) -> bool {
    let digits: Vec<u32> = num
        .to_string()
        .chars()
        .map(|c| c.to_digit(10).unwrap())
        .collect();
    let count = digits.len() as u32;
    let sum: u32 = digits.iter().map(|digit| digit.pow(count)).sum();

    sum == num
}
