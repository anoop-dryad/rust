fn main() {
    let num: u32 = 10;
    println!("{}", difference(num));
}

pub fn square_of_sum(num: u32) -> u32 {
    // (1..=num).sum::<u32>().pow(2) iterator format O(n)
    (num * (num + 1) / 2).pow(2) // O(1)
}

pub fn sum_of_squares(num: u32) -> u32 {
    //(1..=num).map(|n|n.pow(2)).sum() iterator alternative O(n)
    num * (num + 1) * (2 * num + 1) / 6 // O(1)
}

pub fn difference(num: u32) -> u32 {
    square_of_sum(num) - sum_of_squares(num)
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn square_of_sum_1() {
        assert_eq!(1, square_of_sum(1));
    }
    #[test]
    fn square_of_sum_5() {
        assert_eq!(225, square_of_sum(5));
    }
    #[test]
    fn square_of_sum_100() {
        assert_eq!(25_502_500, square_of_sum(100));
    }
    #[test]
    fn sum_of_squares_1() {
        assert_eq!(1, sum_of_squares(1));
    }
    #[test]
    fn sum_of_squares_5() {
        assert_eq!(55, sum_of_squares(5));
    }
    #[test]
    fn sum_of_squares_100() {
        assert_eq!(338_350, sum_of_squares(100));
    }
    #[test]
    fn difference_1() {
        assert_eq!(0, difference(1));
    }
    #[test]
    fn difference_5() {
        assert_eq!(170, difference(5));
    }
    #[test]
    fn difference_100() {
        assert_eq!(25_164_150, difference(100));
    }
}
