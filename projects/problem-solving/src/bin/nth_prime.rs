/*
Instructions
Given a number n, determine what the nth prime is.

By listing the first six prime numbers: 2, 3, 5, 7, 11, and 13, we can see that the 6th prime is 13.
If your language provides methods in the standard library to deal with prime numbers,
pretend they don't exist and implement them yourself.

Zero based indexing
Remember that while people commonly count with 1-based indexing (i.e. "the 6th prime is 13"),
many programming languages, including Rust, use 0-based indexing (i.e. primes[5] == 13).
Use 0-based indexing for your implementation.
*/

fn main() {
    let num = 15;
    println!("{num}th prime is {}", nth(num));
}

pub fn nth(n: u32) -> u32 {
    (2..).filter(|&c| is_prime(c)).nth(n as usize).unwrap()
}

fn is_prime(n: u32) -> bool {
    (2..=n.isqrt()).all(|c| !n.is_multiple_of(c))
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn first_prime() {
        let output = nth(0);
        let expected = 2;
        assert_eq!(output, expected);
    }
    #[test]
    fn second_prime() {
        let output = nth(1);
        let expected = 3;
        assert_eq!(output, expected);
    }
    #[test]
    fn sixth_prime() {
        let output = nth(5);
        let expected = 13;
        assert_eq!(output, expected);
    }
    #[test]
    fn big_prime() {
        let output = nth(10_000);
        let expected = 104_743;
        assert_eq!(output, expected);
    }
}
