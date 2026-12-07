use clap::Parser;
use std::path::Path;
use textstat::{run, run_dir};
// main should just be an orchestrator interface and an only connection between the outside world and library.

/// Analyze text files and report word statistics.
#[derive(Parser, Debug)]
#[command(version, about)]
struct Args {
    /// Path can be filepath or path to a folder. its positional and the first argument.
    path: String, // primary input should be positional

    /// Number of top words to be displayed
    #[arg(short, long, default_value_t = 2, value_name = "N", value_parser= at_least_one)]
    top: usize,
}

fn at_least_one(s: &str) -> Result<usize, String> {
    let n: usize = s.parse().map_err(|_| format!("`{s}` isn't a number"))?;
    if n >= 1 && n <= 10 {
        Ok(n)
    } else {
        Err("must be in the range 1 .. 10".into())
    }
}
fn main() {
    let Args { path, top } = Args::parse();
    if Path::new(&path).is_dir() {
        match run_dir(&path) {
            Ok(stats) => {
                for (path, textstat) in stats {
                    println!();
                    println!(
                        "** Text Stat Summary for the file {:?} **\n\n{}",
                        path.as_path(),
                        textstat.summary()
                    );
                    println!("** Top {top} Words **\n");
                    for (word, count) in textstat.top_k_words(top) {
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
        match run(&path) {
            Ok(stats) => {
                println!();
                println!("** Text Stat Summary **\n\n{}", stats.summary());
                println!("** Top {top} Words **\n");
                for (word, count) in stats.top_k_words(top) {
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
