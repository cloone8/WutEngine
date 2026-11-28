#![doc = include_str!("../README.md")]

use core::fmt::Display;
use std::collections::HashMap;
use std::env;
use std::ffi::OsStr;
use std::ffi::OsString;
use std::fmt;
use std::fmt::Formatter;

mod arg_name;

pub use arg_name::*;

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

    /// Implementation for [`Self::parse`] to prevent excessive codegen
    fn parse_impl(&self, args: &[MaybeOsString]) -> Result<Parsed, ParseErrors> {
        let mut parsed: HashMap<_, Vec<_>> = HashMap::new();
        let mut errors = ParseErrors::new();

        let mut i = 0;

        while i < args.len() {
            let arg = &args[i];
            i += 1;

            // First we check if the key can be parsed
            let (key, val) = match parse_key(arg) {
                Ok(kv) => kv,
                Err(e) => {
                    errors.push(e);
                    continue;
                }
            };

            // Next, we check if the parsed key is one of our registered
            // arguments
            let Some(arg_type) = self.find_arg(&key) else {
                errors.push(ParseErr::UnknownKey(key.to_string()));
                continue;
            };

            let next = peek_next_value(args, i);
            let mut next_consumed = false;

            match Self::parse_single_arg(&key, arg_type, val, next, &mut next_consumed) {
                Ok(val) => {
                    parsed.entry(key).or_default().push(val);

                    if next_consumed {
                        i += 1;
                    }
                }
                Err(e) => {
                    errors.push(e);
                }
            }
        }

        if errors.is_empty() {
            Ok(Parsed { args: parsed })
        } else {
            Err(errors)
        }
    }

    fn parse_single_arg(
        key: &KeyName,
        arg_type: ArgType,
        val: Option<MaybeOsString>,
        next: Option<&MaybeOsString>,
        next_consumed: &mut bool,
    ) -> Result<ArgValue, ParseErr> {
        match arg_type {
            ArgType::Switch => Self::parse_single_bool_arg(val, next, next_consumed),
            ArgType::Single | ArgType::Multiple => {
                Self::parse_single_string_arg(key, val, next, next_consumed)
            }
        }
    }

    fn parse_single_bool_arg(
        val: Option<MaybeOsString>,
        next: Option<&MaybeOsString>,
        next_consumed: &mut bool,
    ) -> Result<ArgValue, ParseErr> {
        //  We accept no values, and boolean-parsable values.

        if let Some(val) = val {
            // The key itself had a value, like `--switch=true`
            // This must be valid

            if let Some(as_bool) = get_as_boolean_val(&val) {
                Ok(ArgValue::Bool(as_bool))
            } else {
                Err(ParseErr::InvalidBool(val))
            }
        } else if let Some(val_from_next) = next
            && let Some(as_bool) = get_as_boolean_val(&val_from_next)
        {
            // If the next argument is a value, and a boolean too, we
            // use it as the value for this switch
            *next_consumed = true;
            Ok(ArgValue::Bool(as_bool))
        } else {
            // Empty, which is interpreted as `true`
            Ok(ArgValue::Bool(true))
        }
    }

    fn parse_single_string_arg(
        key: &KeyName,
        val: Option<MaybeOsString>,
        next: Option<&MaybeOsString>,
        next_consumed: &mut bool,
    ) -> Result<ArgValue, ParseErr> {
        // String arguments allow any value for now. They'll be parsed to more
        // specific types later
        if let Some(val) = val {
            Ok(ArgValue::String(val))
        } else if let Some(val_from_next) = next {
            *next_consumed = true;
            Ok(ArgValue::String(val_from_next.clone()))
        } else {
            // A value must be given for non-switch arg types
            Err(ParseErr::MissingValue(key.to_string()))
        }
    }

    /// Find the matching argument type for the given key name.
    /// If no registered argument could be found, returns [`None`]
    fn find_arg(&self, name: &KeyName) -> Option<ArgType> {
        self.known_args
            .iter()
            .find(|known| known.0.key_matches(name))
            .map(|known| known.1)
    }

    /// Parses the given argument set according to the registered arguments
    /// in this parser. For accepted argument set types, see the implementors of
    /// [`AsArgSet`]
    pub fn parse(&self, args: impl AsArgSet) -> Result<Parsed, ParseErrors> {
        let args = args.as_strings();

        self.parse_impl(&args)
    }
}

/// Attempts to parse the given string as a boolean value
fn get_as_boolean_val(v: &MaybeOsString) -> Option<bool> {
    let as_str = match v {
        MaybeOsString::Os(os_string) => os_string.to_str()?,
        MaybeOsString::Utf8(s) => s.as_str(),
    };

    match as_str.to_ascii_lowercase().as_str() {
        "y" => Some(true),
        "n" => Some(false),
        "yes" => Some(true),
        "no" => Some(false),
        "1" => Some(true),
        "0" => Some(false),
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn peek_next_value(args: &[MaybeOsString], idx: usize) -> Option<&MaybeOsString> {
    if idx >= args.len() {
        return None;
    }

    if parse_key(&args[idx]).is_ok() {
        // Next value is a key so we don't parse it as a value
        return None;
    }

    Some(&args[idx])
}

fn parse_key(key: &MaybeOsString) -> Result<(KeyName, Option<MaybeOsString>), ParseErr> {
    let (key_split, val) = split_on_equals(key);

    let MaybeOsString::Utf8(key_utf8) = key_split else {
        return Err(ParseErr::KeyNonUtf8(key_split));
    };

    let Some(key_name) = get_key_name(&key_utf8) else {
        return Err(ParseErr::KeyExpected(key.clone()));
    };

    Ok((key_name, val))
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, derive_more::Display)]
enum KeyName {
    #[display("--{_0}")]
    Long(String),

    #[display("-{_0}")]
    Short(char),
}

fn get_key_name(s: &str) -> Option<KeyName> {
    if let Some(name) = s.strip_prefix("--") {
        if name.is_empty() {
            None
        } else {
            Some(KeyName::Long(name.to_string()))
        }
    } else if let Some(short) = s.strip_prefix("-") {
        if short.chars().nth(1).is_some() {
            // Short keys have only one character
            None
        } else {
            short.chars().next().map(KeyName::Short)
        }
    } else {
        None
    }
}

fn split_on_equals(s: &MaybeOsString) -> (MaybeOsString, Option<MaybeOsString>) {
    const DELIMITER: u8 = b'=';

    match s {
        MaybeOsString::Os(os_string) => {
            let bytes = os_string.as_encoded_bytes();

            if let Some(delimiter_pos) = bytes.iter().position(|byte| *byte == DELIMITER) {
                let (key, delim_val) = bytes.split_at(delimiter_pos);
                let val = &delim_val[1..]; // Strip delimiter itself

                // SAFETY: OsStr is an "unspecified superset of UTF-8", and thus
                // also of ascii. This means that splitting on the `=` ascii char
                // leaves us with two valid halves of the same unspecified encoding
                let key = unsafe { OsStr::from_encoded_bytes_unchecked(key) };

                // SAFETY: Same as above
                let val = unsafe { OsStr::from_encoded_bytes_unchecked(val) };

                (MaybeOsString::from(key), Some(MaybeOsString::from(val)))
            } else {
                (MaybeOsString::Os(os_string.clone()), None)
            }
        }
        MaybeOsString::Utf8(s) => {
            if let Some((key, val)) = s.split_once('=') {
                (
                    MaybeOsString::Utf8(key.to_string()),
                    Some(MaybeOsString::Utf8(val.to_string())),
                )
            } else {
                (MaybeOsString::Utf8(s.clone()), None)
            }
        }
    }
}

pub trait AsArgSet {
    fn as_strings(self) -> Vec<MaybeOsString>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaybeOsString {
    Os(OsString),
    Utf8(String),
}

impl Display for MaybeOsString {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Os(os_string) => os_string.to_string_lossy().fmt(f),
            Self::Utf8(s) => s.fmt(f),
        }
    }
}

impl From<OsString> for MaybeOsString {
    #[inline]
    fn from(value: OsString) -> Self {
        match value.into_string() {
            Ok(s) => MaybeOsString::Utf8(s),
            Err(os) => MaybeOsString::Os(os),
        }
    }
}

impl From<&OsStr> for MaybeOsString {
    #[inline]
    fn from(value: &OsStr) -> Self {
        Self::from(value.to_os_string())
    }
}

impl From<String> for MaybeOsString {
    #[inline]
    fn from(value: String) -> Self {
        Self::Utf8(value)
    }
}

impl From<&str> for MaybeOsString {
    #[inline]
    fn from(value: &str) -> Self {
        Self::Utf8(value.to_string())
    }
}

impl AsArgSet for &[&str] {
    fn as_strings(self) -> Vec<MaybeOsString> {
        self.iter().copied().map(MaybeOsString::from).collect()
    }
}

impl AsArgSet for &[&OsStr] {
    fn as_strings(self) -> Vec<MaybeOsString> {
        self.iter().copied().map(MaybeOsString::from).collect()
    }
}

impl AsArgSet for env::ArgsOs {
    fn as_strings(self) -> Vec<MaybeOsString> {
        self.skip(1).map(MaybeOsString::from).collect()
    }
}

#[derive(Debug)]
pub struct Parsed {
    args: HashMap<KeyName, Vec<ArgValue>>,
}

#[derive(Debug, Clone, derive_more::Display)]
enum ArgValue {
    #[display("{_0}")]
    Bool(bool),

    #[display("{_0}")]
    String(MaybeOsString),
}

impl Display for Parsed {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for (key, vals) in &self.args {
            if vals.is_empty() {
                writeln!(f, "{key}")?
            } else {
                for val in vals {
                    writeln!(f, "{key}: {val}")?
                }
            }
        }

        Ok(())
    }
}

#[derive(Debug, derive_more::Error)]
pub struct ParseErrors(#[error(not(source))] Vec<ParseErr>);

impl ParseErrors {
    const fn new() -> Self {
        Self(Vec::new())
    }

    fn push(&mut self, err: ParseErr) {
        self.0.push(err);
    }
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

#[derive(Debug, derive_more::Display, derive_more::Error)]
pub enum ParseErr {
    #[display("Expected key, got argument: {_0}")]
    KeyExpected(#[error(not(source))] MaybeOsString),

    #[display("Unknown argument: {_0}")]
    UnknownKey(#[error(not(source))] String),

    #[display("Key is not valid UTF-8: {_0}")]
    KeyNonUtf8(#[error(not(source))] MaybeOsString),

    #[display("Invalid boolean value given: {_0}")]
    InvalidBool(#[error(not(source))] MaybeOsString),

    #[display("Missing value for key: {_0}")]
    MissingValue(#[error(not(source))] String),
}

#[cfg(test)]
mod test {}
