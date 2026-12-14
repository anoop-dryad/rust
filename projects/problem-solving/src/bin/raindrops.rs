/*
Introduction
Raindrops is a slightly more complex version of the FizzBuzz challenge, a classic interview question.

Instructions
Your task is to convert a number into its corresponding raindrop sounds.

If a given number:

is divisible by 3, add "Pling" to the result.
is divisible by 5, add "Plang" to the result.
is divisible by 7, add "Plong" to the result.
is not divisible by 3, 5, or 7, the result should be the number as a string.
Examples
28 is divisible by 7, but not 3 or 5, so the result would be "Plong".
30 is divisible by 3 and 5, but not 7, so the result would be "PlingPlang".
34 is not divisible by 3, 5, or 7, so the result would be "34".
Note
A common way to test if one number is evenly divisible by another is to compare the remainder or modulus to zero. Most languages provide operators or functions for one (or both) of these.
*/

fn main() {
    let num = 34;
    println!("result : {}", raindrops(num));
}

pub fn raindrops(n: u32) -> String {
    let mut result: String = String::new();
    if n.is_multiple_of(3) {
        result.push_str("Pling");
    }
    if n.is_multiple_of(5) {
        result.push_str("Plang");
    }
    if n.is_multiple_of(7) {
        result.push_str("Plong");
    }
    if result.is_empty() {
        result = n.to_string();
    }

    result
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn the_sound_for_1_is_1() {
        let input = 1;
        let output = raindrops(input);
        let expected = "1";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_3_is_pling() {
        let input = 3;
        let output = raindrops(input);
        let expected = "Pling";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_5_is_plang() {
        let input = 5;
        let output = raindrops(input);
        let expected = "Plang";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_7_is_plong() {
        let input = 7;
        let output = raindrops(input);
        let expected = "Plong";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_6_is_pling_as_it_has_a_factor_3() {
        let input = 6;
        let output = raindrops(input);
        let expected = "Pling";
        assert_eq!(output, expected);
    }
    #[test]
    fn test_2_to_the_power_3_does_not_make_a_raindrop_sound_as_3_is_the_exponent_not_the_base() {
        let input = 8;
        let output = raindrops(input);
        let expected = "8";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_9_is_pling_as_it_has_a_factor_3() {
        let input = 9;
        let output = raindrops(input);
        let expected = "Pling";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_10_is_plang_as_it_has_a_factor_5() {
        let input = 10;
        let output = raindrops(input);
        let expected = "Plang";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_14_is_plong_as_it_has_a_factor_of_7() {
        let input = 14;
        let output = raindrops(input);
        let expected = "Plong";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_15_is_pling_plang_as_it_has_factors_3_and_5() {
        let input = 15;
        let output = raindrops(input);
        let expected = "PlingPlang";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_21_is_pling_plong_as_it_has_factors_3_and_7() {
        let input = 21;
        let output = raindrops(input);
        let expected = "PlingPlong";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_25_is_plang_as_it_has_a_factor_5() {
        let input = 25;
        let output = raindrops(input);
        let expected = "Plang";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_27_is_pling_as_it_has_a_factor_3() {
        let input = 27;
        let output = raindrops(input);
        let expected = "Pling";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_35_is_plang_plong_as_it_has_factors_5_and_7() {
        let input = 35;
        let output = raindrops(input);
        let expected = "PlangPlong";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_49_is_plong_as_it_has_a_factor_7() {
        let input = 49;
        let output = raindrops(input);
        let expected = "Plong";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_52_is_52() {
        let input = 52;
        let output = raindrops(input);
        let expected = "52";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_105_is_pling_plang_plong_as_it_has_factors_3_5_and_7() {
        let input = 105;
        let output = raindrops(input);
        let expected = "PlingPlangPlong";
        assert_eq!(output, expected);
    }
    #[test]
    fn the_sound_for_3125_is_plang_as_it_has_a_factor_5() {
        let input = 3125;
        let output = raindrops(input);
        let expected = "Plang";
        assert_eq!(output, expected);
    }
}
