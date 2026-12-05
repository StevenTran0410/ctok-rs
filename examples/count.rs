use ctok_rs::{counter, token_count, Family};
use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.len() > 2 {
        eprintln!("usage: count <text> [version]");
        return ExitCode::FAILURE;
    }

    let text = &args[0];
    if let Some(version) = args.get(1) {
        match token_count(text, version) {
            Ok(n) => {
                println!("{n}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        }
    } else {
        for family in [Family::V3, Family::V4_7, Family::V4_8] {
            match counter(family) {
                Ok(c) => println!("{}: {}", family.name(), c.count(text)),
                Err(err) => {
                    eprintln!("{err}");
                    return ExitCode::FAILURE;
                }
            }
        }
        ExitCode::SUCCESS
    }
}
