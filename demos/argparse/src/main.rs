//! Temp for argparse testing

use std::process;

fn main() {
    let parser = wutengine_argparse::ArgParser::new();

    let parsed = match parser.parse(std::env::args_os()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("ERROR: {e}");
            process::exit(1);
        }
    };

    println!("ARGS:\n{parsed}");
}
