use std::env;

/*
Your task is to reverse a given string.
Some examples:
Turn "stressed" into "desserts".
Turn "strops" into "sports".
Turn "racecar" into "racecar".
*/

fn main() {
    let args: Vec<String> = env::args().collect();
    let text_to_reverse = match args.get(1) {
        Some(text) => text,
        None => {
            eprintln!("Invalid user input");
            return;
        }
    };

    let reversed_text = reverse(text_to_reverse);
    println!("reversed text : {}", reversed_text);
}

fn reverse(text: &str) -> String {
    text.chars().rev().collect()
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn an_empty_string() {
        let input = "";
        let output = reverse(input);
        let expected = "";
        assert_eq!(output, expected);
    }

    #[test]
    fn a_word() {
        let input = "robot";
        let output = reverse(input);
        let expected = "tobor";
        assert_eq!(output, expected);
    }

    #[test]
    fn a_capitalized_word() {
        let input = "Ramen";
        let output = reverse(input);
        let expected = "nemaR";
        assert_eq!(output, expected);
    }

    #[test]
    fn a_sentence_with_punctuation() {
        let input = "I'm hungry!";
        let output = reverse(input);
        let expected = "!yrgnuh m'I";
        assert_eq!(output, expected);
    }

    #[test]
    fn a_palindrome() {
        let input = "racecar";
        let output = reverse(input);
        let expected = "racecar";
        assert_eq!(output, expected);
    }

    #[test]
    fn an_even_sized_word() {
        let input = "drawer";
        let output = reverse(input);
        let expected = "reward";
        assert_eq!(output, expected);
    }

    #[test]
    fn wide_characters() {
        let input = "子猫";
        let output = reverse(input);
        let expected = "猫子";
        assert_eq!(output, expected);
    }
}
