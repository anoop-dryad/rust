use std::env;
use textstat::run;

fn main() {
    let args: Vec<String> = env::args().collect();

    // args[0] is always the program name itself.
    // args[1] is the first real argument (the file path).
    let path = match args.get(1) {
        Some(file_path) => file_path,
        None => {
            eprintln!("Usage: textstat <file_path>");
            return;
        }
    };

    match run(path) {
        Ok(stats) => {
            println!("{}", stats.summary());
            println!("Top words:");
            for (word, count) in stats.top_n_words(3) {
                println!("  {word}  ({count})");
            }
        }
        Err(err) => eprintln!("Error reading path {path} : {err}"),
    };
}
