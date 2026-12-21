/*
Introduction
Bob is a lackadaisical teenager.
He likes to think that he's very cool.
And he definitely doesn't get excited about things. That wouldn't be cool.
When people talk to him, his responses are pretty limited.

Instructions
Your task is to determine what Bob will reply to someone when they say something to him or ask him a question.

Bob only ever answers one of five things:

"Sure." This is his response if you ask him a question, such as "How are you?" The convention used for questions is that it ends with a question mark.
"Whoa, chill out!" This is his answer if you YELL AT HIM. The convention used for yelling is ALL CAPITAL LETTERS.
"Calm down, I know what I'm doing!" This is what he says if you yell a question at him.
"Fine. Be that way!" This is how he responds to silence. The convention used for silence is nothing, or various combinations of whitespace characters.
"Whatever." This is what he answers to anything else.
*/
fn main() {
    println!("Bob response: {}", reply("THIS IS IT? "));
}
pub fn reply(message: &str) -> &str {
    let message = message.trim();

    let silence = message.is_empty();
    let question = message.ends_with("?");
    let yelling = message.chars().any(|f| f.is_alphabetic()) && message.to_uppercase() == message;

    match (silence, yelling, question) {
        (true, _, _) => "Fine. Be that way!",
        (_, true, true) => "Calm down, I know what I'm doing!",
        (_, true, _) => "Whoa, chill out!",
        (_, _, true) => "Sure.",
        _ => "Whatever.",
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn asking_a_question() {
        assert_eq!(
            reply("Does this cryogenic chamber make me look fat?"),
            "Sure."
        );
    }
    #[test]
    fn shouting() {
        assert_eq!(reply("WATCH OUT!"), "Whoa, chill out!");
    }
    #[test]
    fn forceful_question() {
        assert_eq!(
            reply("WHAT'S GOING ON?"),
            "Calm down, I know what I'm doing!"
        );
    }
    #[test]
    fn silence() {
        assert_eq!(reply(""), "Fine. Be that way!");
    }
    #[test]
    fn stating_something() {
        assert_eq!(reply("Tom-ay-to, tom-aaaah-to."), "Whatever.");
    }
    #[test]
    fn asking_a_numeric_question() {
        assert_eq!(reply("You are, what, like 15?"), "Sure.");
    }
    #[test]
    fn asking_gibberish() {
        assert_eq!(reply("fffbbcbeab?"), "Sure.");
    }
    #[test]
    fn question_with_no_letters() {
        assert_eq!(reply("4?"), "Sure.");
    }
    #[test]
    fn non_letters_with_question() {
        assert_eq!(reply(":) ?"), "Sure.");
    }
    #[test]
    fn prattling_on() {
        assert_eq!(reply("Wait! Hang on. Are you going to be OK?"), "Sure.");
    }
    #[test]
    fn ending_with_whitespace() {
        assert_eq!(reply("Okay if like my  spacebar  quite a bit?   "), "Sure.");
    }
    #[test]
    fn multiple_line_question() {
        assert_eq!(
            reply("\nDoes this cryogenic chamber make\n me look fat?"),
            "Sure."
        );
    }
    #[test]
    fn shouting_gibberish() {
        assert_eq!(reply("FCECDFCAAB"), "Whoa, chill out!");
    }
    #[test]
    fn shouting_a_statement_containing_a_question_mark() {
        assert_eq!(reply("DO LIONS EAT PEOPLE? AHHHHH."), "Whoa, chill out!");
    }
    #[test]
    fn shouting_numbers() {
        assert_eq!(reply("1, 2, 3 GO!"), "Whoa, chill out!");
    }
    #[test]
    fn shouting_with_special_characters() {
        assert_eq!(
            reply("ZOMG THE %^*@#$(*^ ZOMBIES ARE COMING!!11!!1!"),
            "Whoa, chill out!"
        );
    }
    #[test]
    fn shouting_with_no_exclamation_mark() {
        assert_eq!(reply("I HATE THE DENTIST"), "Whoa, chill out!");
    }
    #[test]
    fn prolonged_silence() {
        assert_eq!(reply("          "), "Fine. Be that way!");
    }
    #[test]
    fn alternate_silence() {
        assert_eq!(reply("\t\t\t\t\t\t\t\t\t\t"), "Fine. Be that way!");
    }
    #[test]
    fn other_whitespace() {
        assert_eq!(reply("\n\r \t"), "Fine. Be that way!");
    }
    #[test]
    fn talking_forcefully() {
        assert_eq!(reply("Hi there!"), "Whatever.");
    }
    #[test]
    fn using_acronyms_in_regular_speech() {
        assert_eq!(
            reply("It's OK if you don't want to go work for NASA."),
            "Whatever."
        );
    }
    #[test]
    fn no_letters() {
        assert_eq!(reply("1, 2, 3"), "Whatever.");
    }
    #[test]
    fn statement_containing_question_mark() {
        assert_eq!(reply("Ending with ? means a question."), "Whatever.");
    }
    #[test]
    fn starting_with_whitespace() {
        assert_eq!(reply("         hmmmmmmm..."), "Whatever.");
    }
    #[test]
    fn non_question_ending_with_whitespace() {
        assert_eq!(
            reply("This is a statement ending with whitespace      "),
            "Whatever."
        );
    }
}
