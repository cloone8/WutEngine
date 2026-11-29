//! Command-line arguments and their parsing

use std::ffi::OsString;
use std::sync::OnceLock;

pub use wutengine_argparse::ArgName;
use wutengine_argparse::ArgParser;
pub use wutengine_argparse::ArgType;
use wutengine_argparse::ParseErr;
pub use wutengine_argparse::Parsed;
use wutengine_sync::Mutex;

static ARG_PARSER: Mutex<Option<ArgParser>> = Mutex::new(None);
static PARSE_RESULT: OnceLock<Parsed> = OnceLock::new();

/// Initializes the default global argument parser. Should only be called once, by the engine
/// runtime during startup.
pub(crate) fn init_default_argument_parser() {
    profiling::function_scope!();

    let mut global_parser = ARG_PARSER.lock();

    assert!(
        global_parser.is_none(),
        "Global argument parser already initialized"
    );

    assert!(
        PARSE_RESULT.get().is_none(),
        "Arguments have already been parsed"
    );

    let mut arg_parser = ArgParser::new();

    // Headless mode
    arg_parser
        .add_arg("headless", ArgType::Switch)
        .expect("Should not clash");

    // Path to config file
    arg_parser
        .add_arg("config", ArgType::KeyVal)
        .expect("Should not clash");

    // Config override
    arg_parser
        .add_arg("set", ArgType::KeyVal)
        .expect("Should not clash");

    // Help
    arg_parser
        .add_arg(("help", 'h'), ArgType::Switch)
        .expect("Should not clash");

    *global_parser = Some(arg_parser);
}

/// Parses the registered global argument list using the given input arguments
pub(crate) fn parse_args(args: impl IntoIterator<Item = impl Into<OsString>>) -> Vec<ParseErr> {
    profiling::function_scope!();

    let mut global_parser_lock = ARG_PARSER.lock();

    assert!(
        PARSE_RESULT.get().is_none(),
        "Arguments have already been parsed"
    );

    let Some(global_parser) = global_parser_lock.as_ref() else {
        panic!("Global parser not initialized");
    };

    let (parsed, errs) = global_parser.parse(args);

    PARSE_RESULT
        .set(parsed)
        .expect("Parse result should not be initialized");

    *global_parser_lock = None;

    errs
}

/// Adds a new argument to the global argument parser. If the argument would clash
/// with an existing argument, returns [`Err`] with the clashing argument name instead.
pub fn add_arg(name: impl Into<ArgName>, arg_type: ArgType) -> Result<(), ArgName> {
    profiling::function_scope!();

    let mut global_parser = ARG_PARSER.lock();

    let Some(global_parser) = global_parser.as_mut() else {
        panic!("Global argument parser not yet initialized");
    };

    global_parser.add_arg(name, arg_type)
}

/// Returns the parsed command-line arguments. This is available to application
/// code once the `started` hook fires.
pub fn get_args() -> &'static Parsed {
    profiling::function_scope!();

    PARSE_RESULT.get().expect("Arguments are not yet parsed")
}
