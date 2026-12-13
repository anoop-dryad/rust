/*
Instructions
Compute the prime factors of a given natural number.

A prime number is only evenly divisible by itself and 1.
Note that 1 is not a prime number.

Example
What are the prime factors of 60?
Our first divisor is 2. 2 goes into 60, leaving 30.
2 goes into 30, leaving 15.
2 doesn't go cleanly into 15. So let's move on to our next divisor, 3.
3 goes cleanly into 15, leaving 5.
3 does not go cleanly into 5. The next possible factor is 4.
4 does not go cleanly into 5. The next possible factor is 5.
5 does go cleanly into 5.
We're left only with 1, so now, we're done.

Our successful divisors in that computation represent the list of prime factors of 60: 2, 2, 3, and 5.
You can check this yourself:
2 * 2 * 3 * 5
= 4 * 15
= 60
*/

fn main() {
    let num = 60;
    println!("factors of {} are : {:?}", num, factors(num));
}

pub fn factors(n: u64) -> Vec<u64> {
    let mut factors: Vec<u64> = vec![];
    let mut temp = n;
    let mut factor = 2;
    while factor * factor <= temp {
        if temp.is_multiple_of(factor) {
            factors.push(factor);
            temp /= factor;
        } else {
            factor += 1;
        }
    }
    if temp > 1 {
        factors.push(temp);
    }
    factors
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn test_factors() {
        assert_eq!(factors(10), vec![2, 5]);
    }

    #[test]
    fn no_factors() {
        let factors = factors(1);
        let expected = [];
        assert_eq!(factors, expected);
    }
    #[test]
    fn prime_number() {
        let factors = factors(2);
        let expected = [2];
        assert_eq!(factors, expected);
    }
    #[test]
    fn another_prime_number() {
        let factors = factors(3);
        let expected = [3];
        assert_eq!(factors, expected);
    }
    #[test]
    fn square_of_a_prime() {
        let factors = factors(9);
        let expected = [3, 3];
        assert_eq!(factors, expected);
    }
    #[test]
    fn product_of_first_prime() {
        let factors = factors(4);
        let expected = [2, 2];
        assert_eq!(factors, expected);
    }
    #[test]
    fn cube_of_a_prime() {
        let factors = factors(8);
        let expected = [2, 2, 2];
        assert_eq!(factors, expected);
    }
    #[test]
    fn product_of_second_prime() {
        let factors = factors(27);
        let expected = [3, 3, 3];
        assert_eq!(factors, expected);
    }
    #[test]
    fn product_of_third_prime() {
        let factors = factors(625);
        let expected = [5, 5, 5, 5];
        assert_eq!(factors, expected);
    }
    #[test]
    fn product_of_first_and_second_prime() {
        let factors = factors(6);
        let expected = [2, 3];
        assert_eq!(factors, expected);
    }
    #[test]
    fn product_of_primes_and_non_primes() {
        let factors = factors(12);
        let expected = [2, 2, 3];
        assert_eq!(factors, expected);
    }
    #[test]
    fn product_of_primes() {
        let factors = factors(901_255);
        let expected = [5, 17, 23, 461];
        assert_eq!(factors, expected);
    }
    #[test]
    fn factors_include_a_large_prime() {
        let factors = factors(93_819_012_551);
        let expected = [11, 9_539, 894_119];
        assert_eq!(factors, expected);
    }
}
