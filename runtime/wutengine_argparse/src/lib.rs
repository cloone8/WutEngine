#![doc = include_str!("../README.md")]

use core::fmt::Display;
use std::ffi::OsString;
use std::fmt;
use std::fmt::Formatter;

mod arg_name;
mod parsed;
mod parsing;

pub use arg_name::*;
pub use parsed::*;

/// An argument parser. Starts off without any options registered
#[derive(Debug, Clone)]
pub struct ArgParser {
    /// All known args and their types
    known_args: Vec<(ArgName, ArgType)>,
}

/// What type of argument we expect
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, derive_more::Display)]
#[display(rename_all = "lowercase")]
pub enum ArgType {
    /// Accept plain `--key`, and `--key=true` or `--key true` formats
    Switch,

    /// An argument that takes one or more values
    KeyVal,
}

impl Default for ArgParser {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl ArgParser {
    /// A new arg parser without any registered arguments
    #[must_use]
    pub fn new() -> Self {
        Self {
            known_args: Vec::new(),
        }
    }

    /// If the given argument would clash with either the short or long name of
    /// a currently registered one, returns that currently registered arg
    fn has_clashing_arg(&self, other: &ArgName) -> Option<&(ArgName, ArgType)> {
        for known_arg in &self.known_args {
            let name = &known_arg.0;

            if name.long == other.long || (name.short.is_some() && name.short == other.short) {
                return Some(known_arg);
            }
        }

        None
    }

    /// Register a new arg so that the parser accepts it. For details on the name
    /// and type, see their respective types [`ArgName`] and [`ArgType`]
    pub fn add_arg(
        &mut self,
        name: impl Into<ArgName>,
        value_type: ArgType,
    ) -> Result<(), ArgName> {
        let name = name.into();

        if let Some(clashing_arg) = self.has_clashing_arg(&name) {
            return Err(clashing_arg.0.clone());
        }

        self.known_args.push((name, value_type));

        Ok(())
    }

    /// Find the matching argument type for the given key name.
    /// If no registered argument could be found, returns [`None`]
    fn find_arg(&self, name: KeyName) -> Option<(usize, ArgType)> {
        for (i, known_arg) in self.known_args.iter().enumerate() {
            if known_arg.0.key_matches(name) {
                return Some((i, known_arg.1));
            }
        }

        None
    }

    /// Parses the given argument set according to the registered arguments
    /// in this parser. Before this returns any results, arguments need to be added
    /// using [`ArgParser::add_arg`]
    pub fn parse(
        &self,
        args: impl IntoIterator<Item = impl Into<OsString>>,
    ) -> Result<Parsed, ParseErrors> {
        profiling::function_scope!();

        let args: Vec<OsString> = args.into_iter().map(Into::into).collect();

        parsing::parse_full(self, args)
    }
}

/// The name of a key found in user-supplied input arguments
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, derive_more::Display)]
enum KeyName<'a> {
    /// A long key, like `--key`
    #[display("--{_0}")]
    Long(&'a str),

    /// A short key, like `-k`
    #[display("-{_0}")]
    Short(char),
}

/// A list of parse errors from a call to [`ArgParser::parse`]
#[derive(Debug, derive_more::Error)]
pub struct ParseErrors(#[error(not(source))] Vec<ParseErr>);

impl ParseErrors {
    /// New and empty
    const fn new() -> Self {
        Self(Vec::new())
    }

    /// Push a new error onto the list
    fn push(&mut self, err: ParseErr) {
        self.0.push(err);
    }

    /// If true, no errors are present
    const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Display for ParseErrors {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for (i, err) in self.0.iter().enumerate() {
            writeln!(f, "{i}: {err}")?;
        }

        Ok(())
    }
}

/// An error while parsing input arguments
#[derive(Debug, derive_more::Display, derive_more::Error)]
pub enum ParseErr {
    /// A key was expected but a value was found
    #[display("Expected key, got argument: {}", _0.to_string_lossy())]
    KeyExpected(#[error(not(source))] OsString),

    /// An unknown argument key was given
    #[display("Unknown argument: {_0}")]
    UnknownKey(#[error(not(source))] String),

    /// An argument key was invalid UTF-8
    #[display("Key is not valid UTF-8: {}", _0.to_string_lossy())]
    KeyNonUtf8(#[error(not(source))] OsString),

    /// A switch was given a non-bool value
    #[display("Invalid boolean value given: {}", _0.to_string_lossy())]
    InvalidBool(#[error(not(source))] OsString),

    /// A non-switch argument was missing its value
    #[display("Missing value for key: {_0}")]
    MissingValue(#[error(not(source))] String),
}

#[cfg(test)]
mod test {
    use std::ffi::OsString;

    use crate::ArgName;
    use crate::ArgParser;
    use crate::ArgType;
    use crate::KeyName;
    use crate::ParseErr;
    use crate::ParseErrors;
    use crate::Parsed;

    /// Shared test parser. Two switches (one without a short name) and two key-value
    /// arguments. Indices: `headless` 0, `verbose` 1, `config` 2, `name` 3
    pub(crate) fn parser() -> ArgParser {
        let mut parser = ArgParser::new();
        parser
            .add_arg("headless", ArgType::Switch)
            .expect("Arg has no clash");
        parser
            .add_arg(("verbose", 'v'), ArgType::Switch)
            .expect("Arg has no clash");
        parser
            .add_arg(("config", 'c'), ArgType::KeyVal)
            .expect("Arg has no clash");
        parser
            .add_arg(("name", 'n'), ArgType::KeyVal)
            .expect("Arg has no clash");
        parser
    }

    /// Parses `args` with [`parser`]
    pub(crate) fn parse(args: &[&str]) -> Result<Parsed, ParseErrors> {
        parser().parse(args.iter().copied())
    }

    /// Parses `args` with [`parser`], expecting it to fail, and returns the errors
    pub(crate) fn parse_errors(args: &[&str]) -> Vec<ParseErr> {
        parser()
            .parse(args.iter().copied())
            .expect_err("parsing should fail")
            .0
    }

    /// Parses `args` with [`parser`], expecting it to succeed
    pub(crate) fn parse_ok(args: &[&str]) -> Parsed {
        parse(args).expect("parsing should succeed")
    }

    /// `prefix` followed by a code unit that isn't valid UTF-8: a `0xFF` byte on Unix, a lone surrogate on Windows
    #[cfg(unix)]
    pub(crate) fn with_invalid_utf8(prefix: &str) -> OsString {
        use std::os::unix::ffi::OsStringExt;

        let mut bytes = prefix.as_bytes().to_vec();
        bytes.push(0xFF);
        OsString::from_vec(bytes)
    }

    /// `prefix` followed by a code unit that isn't valid UTF-8: a `0xFF` byte on Unix, a lone surrogate on Windows
    #[cfg(windows)]
    pub(crate) fn with_invalid_utf8(prefix: &str) -> OsString {
        use std::os::windows::ffi::OsStringExt;

        let mut wide: Vec<u16> = prefix.encode_utf16().collect();
        wide.push(0xD800);
        OsString::from_wide(&wide)
    }

    /// A new parser, and the default one, know no arguments
    #[test]
    fn new_and_default_are_empty() {
        assert!(ArgParser::new().known_args.is_empty(), "new");
        assert!(ArgParser::default().known_args.is_empty(), "default");
    }

    /// Registered arguments are kept in registration order, with their types
    #[test]
    fn add_arg_keeps_order() {
        let parser = parser();

        let names: Vec<&str> = parser
            .known_args
            .iter()
            .map(|(name, _)| name.long.as_str())
            .collect();
        let types: Vec<ArgType> = parser.known_args.iter().map(|(_, ty)| *ty).collect();

        assert_eq!(
            names,
            ["headless", "verbose", "config", "name"],
            "long names"
        );
        assert_eq!(
            types,
            [
                ArgType::Switch,
                ArgType::Switch,
                ArgType::KeyVal,
                ArgType::KeyVal
            ],
            "types"
        );
    }

    /// Registering a second argument with the same long name gives the existing argument as the error,
    /// even with a different type, and doesn't register the new one
    #[test]
    fn add_arg_long_clash_errors() {
        let mut parser = parser();

        assert_eq!(
            parser.add_arg("headless", ArgType::KeyVal),
            Err(ArgName::from("headless")),
            "error is the existing argument"
        );
        assert_eq!(parser.known_args.len(), 4, "not registered");
    }

    /// Registering a second argument with the same short name gives the existing argument as the error,
    /// even with a different long name, and doesn't register the new one
    #[test]
    fn add_arg_short_clash_errors() {
        let mut parser = parser();

        assert_eq!(
            parser.add_arg(("colour", 'c'), ArgType::KeyVal),
            Err(ArgName::from(("config", 'c'))),
            "error is the existing argument"
        );
        assert_eq!(parser.known_args.len(), 4, "not registered");
    }

    /// A clash is reported even when the new argument is identical to the existing one
    #[test]
    fn add_arg_identical_clash_errors() {
        let mut parser = parser();

        assert_eq!(
            parser.add_arg(("name", 'n'), ArgType::KeyVal),
            Err(ArgName::from(("name", 'n'))),
            "error is the existing argument"
        );
        assert_eq!(parser.known_args.len(), 4, "not registered");
    }

    /// Two arguments without short names don't clash with each other
    #[test]
    fn add_arg_without_short_names_no_clash() {
        let mut parser = ArgParser::new();

        assert_eq!(parser.add_arg("first", ArgType::Switch), Ok(()), "first");
        assert_eq!(parser.add_arg("second", ArgType::Switch), Ok(()), "second");
        assert_eq!(parser.known_args.len(), 2, "both registered");
    }

    /// Short names are case sensitive, so `-c` and `-C` don't clash
    #[test]
    fn add_arg_short_names_case_sensitive() {
        let mut parser = parser();

        assert_eq!(
            parser.add_arg(("colour", 'C'), ArgType::KeyVal),
            Ok(()),
            "no clash with -c"
        );
        assert_eq!(parser.known_args.len(), 5, "registered next to -c");
    }

    /// `find_arg` finds an argument by its long or its short name, and gives its index and type
    #[test]
    fn find_arg_long_and_short() {
        let parser = parser();

        assert_eq!(
            parser.find_arg(KeyName::Long("headless")),
            Some((0, ArgType::Switch)),
            "long name of an argument without a short name"
        );
        assert_eq!(
            parser.find_arg(KeyName::Long("config")),
            Some((2, ArgType::KeyVal)),
            "long name"
        );
        assert_eq!(
            parser.find_arg(KeyName::Short('c')),
            Some((2, ArgType::KeyVal)),
            "short name gives the same index as the long name"
        );
        assert_eq!(
            parser.find_arg(KeyName::Short('n')),
            Some((3, ArgType::KeyVal)),
            "short name"
        );
    }

    /// `find_arg` gives `None` for unregistered names
    #[test]
    fn find_arg_unknown() {
        let parser = parser();

        assert_eq!(parser.find_arg(KeyName::Long("nope")), None, "unknown long");
        assert_eq!(parser.find_arg(KeyName::Short('x')), None, "unknown short");
        assert_eq!(
            parser.find_arg(KeyName::Short('h')),
            None,
            "first letter of an argument without a short name"
        );
        assert_eq!(
            parser.find_arg(KeyName::Long("c")),
            None,
            "short name given as a long key"
        );
    }

    /// Key names display with their dash prefixes
    #[test]
    fn key_name_display() {
        assert_eq!(KeyName::Long("config").to_string(), "--config", "long");
        assert_eq!(KeyName::Short('c').to_string(), "-c", "short");
    }

    /// The error list displays every error on its own line, numbered in order
    #[test]
    fn parse_errors_display() {
        let mut errors = ParseErrors::new();
        assert!(errors.is_empty(), "new list is empty");

        errors.push(ParseErr::UnknownKey("--nope".to_owned()));
        errors.push(ParseErr::KeyExpected(OsString::from("value")));
        assert!(!errors.is_empty(), "list with errors is not empty");

        assert_eq!(
            errors.to_string(),
            "0: Unknown argument: --nope\n1: Expected key, got argument: value\n",
            "display"
        );
    }

    /// Every error variant names the offending input in its message
    #[test]
    fn parse_err_display() {
        let cases = [
            (
                ParseErr::KeyExpected(OsString::from("value")),
                "Expected key, got argument: value",
            ),
            (
                ParseErr::UnknownKey("--nope".to_owned()),
                "Unknown argument: --nope",
            ),
            (
                ParseErr::KeyNonUtf8(OsString::from("--key")),
                "Key is not valid UTF-8: --key",
            ),
            (
                ParseErr::InvalidBool(OsString::from("maybe")),
                "Invalid boolean value given: maybe",
            ),
            (
                ParseErr::MissingValue("--name".to_owned()),
                "Missing value for key: --name",
            ),
        ];

        for (err, expected) in cases {
            assert_eq!(err.to_string(), expected, "display of {err:?}");
        }
    }
}
