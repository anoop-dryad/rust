use std::env;
use textstat::run;

// main should just be an orchestrator interface and an only connection between the outside world and library.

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

    let top_k: usize = match args.get(2) {
        Some(k) => match k.parse() {
            Ok(n) => n,
            Err(_) => {
                eprintln!("Invalid number for top-k : {k}");
                return;
            }
        },
        None => 2,
    };

    match run(path) {
        Ok(stats) => {
            println!();
            println!("** Text Stat Summary **\n\n{}", stats.summary());
            println!("** Top {top_k} Words **\n");
            for (word, count) in stats.top_k_words(top_k) {
                println!("{word} -- {count}");
            }
            println!();
        }
        Err(e) => {
            eprintln!("error occured while redaing the file ocntent : {e}");
        }
    }
}
