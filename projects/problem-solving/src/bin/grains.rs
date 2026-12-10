/*
Introduction
There once was a wise servant who saved the life of a prince. The king promised to pay whatever the servant could dream up.
Knowing that the king loved chess, the servant told the king he would like to have grains of wheat.
One grain on the first square of a chessboard, with the number of grains doubling on each successive square.

Instructions
Calculate the number of grains of wheat on a chessboard.
A chessboard has 64 squares. Square 1 has one grain, square 2 has two grains, square 3 has four grains, and so on, doubling each time.

Write code that calculates:
the number of grains on a given square
the total number of grains on the chessboard
*/

fn main() {
    println!("total grains : {}", total())
}

pub fn square(s: u32) -> u64 {
    2_u64.pow(s - 1)
}

pub fn total() -> u64 {
    (1..=64).map(square).sum()
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn grains_on_square_1() {
        assert_eq!(square(1), 1);
    }
    #[test]
    fn grains_on_square_2() {
        assert_eq!(square(2), 2);
    }
    #[test]
    fn grains_on_square_3() {
        assert_eq!(square(3), 4);
    }
    #[test]
    fn grains_on_square_4() {
        assert_eq!(square(4), 8);
    }
    #[test]
    fn grains_on_square_16() {
        assert_eq!(square(16), 32_768);
    }
    #[test]
    fn grains_on_square_32() {
        assert_eq!(square(32), 2_147_483_648);
    }
    #[test]
    fn grains_on_square_64() {
        assert_eq!(square(64), 9_223_372_036_854_775_808);
    }
    #[test]
    #[should_panic]
    fn square_0_is_invalid() {
        square(0);
    }
    #[test]
    #[should_panic]
    fn square_greater_than_64_is_invalid() {
        square(65);
    }
    #[test]
    fn returns_the_total_number_of_grains_on_the_board() {
        assert_eq!(total(), 18_446_744_073_709_551_615);
    }
}
