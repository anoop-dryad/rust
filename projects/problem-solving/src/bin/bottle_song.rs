/*
Recite the lyrics to that popular children's repetitive song: Ten Green Bottles.
Note that not all verses are identical.

Ten green bottles hanging on the wall,
Ten green bottles hanging on the wall,
And if one green bottle should accidentally fall,
There'll be nine green bottles hanging on the wall.

Nine green bottles hanging on the wall,
Nine green bottles hanging on the wall,
And if one green bottle should accidentally fall,
There'll be eight green bottles hanging on the wall.
*/

fn main() {
    println!("{}", recite(2, 2));
}

fn recite(start_bottles: u32, take_down: u32) -> String {
    let mut song: Vec<String> = vec![];
    for i in 0..take_down {
        if i > 0 {
            song.push(String::new());
        }

        let bottles = start_bottles - i;
        let first_line = capitalize(&format!(
            "{} green {} hanging on the wall,",
            static_word_matcher(bottles),
            if bottles == 1 { "bottle" } else { "bottles" }
        ));
        song.push(first_line.clone());
        song.push(first_line);
        let third_line = "And if one green bottle should accidentally fall,".to_string();
        song.push(third_line);
        let remaining = bottles - 1;
        let fourth_line = format!(
            "There'll be {} green {} hanging on the wall.",
            static_word_matcher(remaining),
            if remaining == 1 { "bottle" } else { "bottles" }
        );
        song.push(fourth_line);
    }

    song.join("\n")
}

fn static_word_matcher(num: u32) -> &'static str {
    match num {
        0 => "no",
        1 => "one",
        2 => "two",
        3 => "three",
        4 => "four",
        5 => "five",
        6 => "six",
        7 => "seven",
        8 => "eight",
        9 => "nine",
        10 => "ten",
        _ => unreachable!("bottle count is always 0..=10"),
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}
