//! Temp for argparse testing

use std::process;

use wutengine_argparse::ArgType;

fn main() {
    let mut parser = wutengine_argparse::ArgParser::new();

    parser.add_arg(("headless", 'h'), ArgType::Switch);

    let parsed = match parser.parse(std::env::args_os().skip(1)) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("ERROR: {e}");
            process::exit(1);
        }
    };

    println!("ARGS:\n{parsed}");

    println!("{:?}", parsed.get_switch("headless"));
}
