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

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn zero_is_an_armstrong_number() {
        assert!(is_armstrong(0))
    }
    #[test]
    fn single_digit_numbers_are_armstrong_numbers() {
        assert!(is_armstrong(5))
    }
    #[test]
    fn there_are_no_two_digit_armstrong_numbers() {
        assert!(!is_armstrong(10))
    }
    #[test]
    fn three_digit_number_that_is_an_armstrong_number() {
        assert!(is_armstrong(153))
    }
    #[test]
    fn three_digit_number_that_is_not_an_armstrong_number() {
        assert!(!is_armstrong(100))
    }
    #[test]
    fn four_digit_number_that_is_an_armstrong_number() {
        assert!(is_armstrong(9_474))
    }
    #[test]
    fn four_digit_number_that_is_not_an_armstrong_number() {
        assert!(!is_armstrong(9_475))
    }
    #[test]
    fn seven_digit_number_that_is_an_armstrong_number() {
        assert!(is_armstrong(9_926_315))
    }
    #[test]
    fn seven_digit_number_that_is_not_an_armstrong_number() {
        assert!(!is_armstrong(9_926_314))
    }
}
