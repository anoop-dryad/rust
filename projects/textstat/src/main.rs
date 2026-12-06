use std::{env, path::Path};
use textstat::{run, run_dir};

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

    if Path::new(path).is_dir() {
        match run_dir(path) {
            Ok(stats) => {
                for (path, textstat) in stats {
                    println!();
                    println!(
                        "** Text Stat Summary for the file {:?} **\n\n{}",
                        path.as_path(),
                        textstat.summary()
                    );
                    println!("** Top {top_k} Words **\n");
                    for (word, count) in textstat.top_k_words(top_k) {
                        println!("{word} -- {count}");
                    }
                    println!();
                }
            }
            Err(e) => {
                eprintln!("error occured while reading the dir content : {e}");
            }
        }
    } else {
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
}
