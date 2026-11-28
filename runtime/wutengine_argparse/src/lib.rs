#![doc = include_str!("../README.md")]

use core::fmt::Display;
use std::env;
use std::ffi::OsStr;
use std::ffi::OsString;
use std::fmt;
use std::fmt::Formatter;

/// An argument parser. Starts off without any options registered
#[derive(Debug, Clone)]
pub struct ArgParser {}

#[derive(Debug, Clone)]
struct ArgName {
    long: String,
    short: Option<char>,
}

impl Default for ArgParser {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl ArgParser {
    pub fn new() -> Self {
        Self {}
    }

    pub fn add_bool(&mut self, name: impl Into<ArgName>) {
        todo!()
    }

    pub fn add_int(&mut self, name: impl Into<ArgName>) {
        todo!()
    }

    pub fn add_string(&mut self, name: impl Into<ArgName>) {
        todo!()
    }

    pub fn add_key_val(
        &mut self,
        name: impl Into<ArgName>,
        value_type: impl ArgValueType,
        multiple: bool,
    ) {
        todo!()
    }

    fn parse_impl(&self, args: Vec<MaybeOsString>) -> Result<Parsed, ParseErr> {
        let mut i = 0;

        while i < args.len() {
            let Some(key) = get_key_name(&args[i]) else {
                return Err(ParseErr::KeyExpected(args[i].clone()));
            };

            i += 1;
        }

        todo!()
    }

    pub fn parse(&self, args: impl AsArgSet) -> Result<Parsed, ParseErr> {
        let args = args.as_strings();

        self.parse_impl(args)
    }
}

#[derive(Debug, Clone, Copy)]
enum KeyName<'a> {
    Long(&'a str),
    Short(char),
}
fn get_key_name(s: &MaybeOsString) -> Option<KeyName> {
    match s {
        MaybeOsString::Utf8(s) => {
            if let Some(name) = s.strip_prefix("--") {
                Some(KeyName::Long(name))
            } else if let Some(short) = s.strip_prefix("-") {
                if short.chars().skip(1).next().is_some() {
                    // Short keys have only one character
                    None
                } else {
                    short.chars().next().map(KeyName::Short)
                }
            } else {
                None
            }
        }
        MaybeOsString::Os(_) => None,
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

impl AsArgSet for env::Args {
    fn as_strings(self) -> Vec<MaybeOsString> {
        self.skip(1).map(MaybeOsString::from).collect()
    }
}

impl AsArgSet for env::ArgsOs {
    fn as_strings(self) -> Vec<MaybeOsString> {
        self.skip(1).map(MaybeOsString::from).collect()
    }
}

pub trait ArgValueType {}
impl ArgValueType for Bool {}
impl ArgValueType for Int {}
impl ArgValueType for Str {}

#[derive(Debug, Clone, Copy)]
pub struct Bool;

#[derive(Debug, Clone, Copy)]
pub struct Int;

#[derive(Debug, Clone, Copy)]
pub struct Str;

#[derive(Debug)]
pub struct Parsed {}

#[derive(Debug, derive_more::Display, derive_more::Error)]
pub enum ParseErr {
    #[display("Expected key, got argument: {_0}")]
    KeyExpected(#[error(not(source))] MaybeOsString),
}

#[cfg(test)]
mod test {}
