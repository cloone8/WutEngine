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

    /// Expect one value
    Single,

    /// The argument can be repeated, and each repetition expects a value
    Multiple,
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
    pub fn add_arg(&mut self, name: impl Into<ArgName>, value_type: ArgType) {
        let name = name.into();

        if let Some(clashing_arg) = self.has_clashing_arg(&name) {
            panic!(
                "New argument clashes with existing argument. New: {name}, existing: {} of type '{}'",
                clashing_arg.0, clashing_arg.1
            );
        }

        self.known_args.push((name, value_type));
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
    /// in this parser. For accepted argument set types, see the implementors of
    /// [`AsArgSet`]
    pub fn parse(
        &self,
        args: impl IntoIterator<Item = impl Into<OsString>>,
    ) -> Result<Parsed, ParseErrors> {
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

    /// If true, no errors are presenn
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
mod test {}
