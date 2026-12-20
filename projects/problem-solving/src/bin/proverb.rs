/*
Instructions
For want of a horseshoe nail, a kingdom was lost, or so the saying goes.

Given a list of inputs, generate the relevant proverb.
For example, given the list ["nail", "shoe", "horse", "rider", "message", "battle", "kingdom"],
you will output the full text of this proverbial rhyme:

For want of a nail the shoe was lost.
For want of a shoe the horse was lost.
For want of a horse the rider was lost.
For want of a rider the message was lost.
For want of a message the battle was lost.
For want of a battle the kingdom was lost.
And all for the want of a nail.

Note that the list of inputs may vary; your solution should be able to handle lists of arbitrary length and content.
No line of the output text should be a static, unchanging string; all should vary according to the input given.
*/
fn main() {
    let list = vec![
        "nail", "shoe", "horse", "rider", "message", "battle", "kingdom",
    ];
    println!("{}", build_proverb(&list));
}

pub fn build_proverb(list: &[&str]) -> String {
    if list.is_empty() {
        return String::new();
    }
    let mut lines: Vec<String> = list
        .windows(2)
        .map(|pair| format!("For want of a {} the {} was lost.", pair[0], pair[1]))
        .collect();
    lines.push(format!("And all for the want of a {}.", list[0]));
    lines.join("\n")
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn zero_pieces() {
        let input = &[];
        let output = build_proverb(input);
        let expected = String::new();
        assert_eq!(output, expected);
    }
    #[test]
    fn one_piece() {
        let input = &["nail"];
        let output = build_proverb(input);
        let expected: String = ["And all for the want of a nail."].join("\n");
        assert_eq!(output, expected);
    }
    #[test]
    fn two_pieces() {
        let input = &["nail", "shoe"];
        let output = build_proverb(input);
        let expected: String = [
            "For want of a nail the shoe was lost.",
            "And all for the want of a nail.",
        ]
        .join("\n");
        assert_eq!(output, expected);
    }
    #[test]
    fn three_pieces() {
        let input = &["nail", "shoe", "horse"];
        let output = build_proverb(input);
        let expected: String = [
            "For want of a nail the shoe was lost.",
            "For want of a shoe the horse was lost.",
            "And all for the want of a nail.",
        ]
        .join("\n");
        assert_eq!(output, expected);
    }
    #[test]
    fn full_proverb() {
        let input = &[
            "nail", "shoe", "horse", "rider", "message", "battle", "kingdom",
        ];
        let output = build_proverb(input);
        let expected: String = [
            "For want of a nail the shoe was lost.",
            "For want of a shoe the horse was lost.",
            "For want of a horse the rider was lost.",
            "For want of a rider the message was lost.",
            "For want of a message the battle was lost.",
            "For want of a battle the kingdom was lost.",
            "And all for the want of a nail.",
        ]
        .join("\n");
        assert_eq!(output, expected);
    }
    #[test]
    fn four_pieces_modernized() {
        let input = &["pin", "gun", "soldier", "battle"];
        let output = build_proverb(input);
        let expected: String = [
            "For want of a pin the gun was lost.",
            "For want of a gun the soldier was lost.",
            "For want of a soldier the battle was lost.",
            "And all for the want of a pin.",
        ]
        .join("\n");
        assert_eq!(output, expected);
    }
}
