//! Parsed output, the result of [`ArgParser::parse`](crate::ArgParser::parse)

use core::error::Error;
use core::fmt;
use core::fmt::Display;
use core::fmt::Formatter;
use std::ffi::OsStr;
use std::ffi::OsString;

use crate::ArgName;
use crate::ArgParser;
use crate::KeyName;

/// Parsed result of calling [`ArgParser::parse`]
#[derive(Debug)]
pub struct Parsed {
    /// The list of argument names
    arg_list: Vec<ArgName>,

    /// The list of argument values, at the same indices
    /// as their names in [`Self::arg_list`]
    arg_vals: Vec<Vec<ArgValue>>,
}

impl Parsed {
    /// Creates a new parsed arguments collection, using the given
    /// source parser as the argument name source.
    ///
    /// `source` and `values` must be the same length, and `values` must
    /// not contain any empty `Vec`s
    pub(crate) fn new(source: &ArgParser, values: Vec<Vec<ArgValue>>) -> Self {
        assert_eq!(
            source.known_args.len(),
            values.len(),
            "Value count mismatch"
        );

        assert!(
            values.iter().all(|vals| !vals.is_empty()),
            "Missing values for some input args"
        );

        Self {
            arg_list: source
                .known_args
                .iter()
                .map(|known| known.0.clone())
                .collect(),
            arg_vals: values,
        }
    }

    fn find_values_for_name(&self, long_name: &str) -> Option<&[ArgValue]> {
        for (i, arg_name) in self.arg_list.iter().enumerate() {
            if arg_name.key_matches(KeyName::Long(long_name)) {
                return Some(&self.arg_vals[i]);
            }
        }

        None
    }

    /// Returns the value for the switch with the given name.
    ///
    /// If multiple values were given, the _last_ value is returned.
    ///
    /// If the argument was not found, returns [`None`].
    /// If the argument was not a switch, panics.
    #[must_use]
    pub fn get_switch(&self, long_name: &str) -> Option<bool> {
        let vals = self.find_values_for_name(long_name)?;

        let ArgValue::Bool(b) = vals.last()? else {
            panic!("Non-bool value for switch '{long_name}'");
        };

        Some(*b)
    }

    /// Returns the [`OsStr`] value for the argument with the given name.
    ///
    /// If multiple values were given, the _last_ value is returned.
    ///
    /// If the argument was not found, returns [`None`].
    /// If the argument was not a string, panics.
    #[must_use]
    pub fn get_string_os(&self, long_name: &str) -> Option<&OsStr> {
        let vals = self.find_values_for_name(long_name)?;

        let ArgValue::String(s) = vals.last()? else {
            panic!("Non-string value for arg '{long_name}'");
        };

        Some(s.as_os_str())
    }

    /// Returns the [`OsStr`] values for the argument with the given name
    ///
    /// Values are returned in order of appearance.
    ///
    /// If the argument was not found, returns an empty [`Vec`].
    /// If the argument was not a string, panics.   
    #[must_use]
    pub fn get_string_os_multiple(&self, long_name: &str) -> Vec<&OsStr> {
        let Some(vals) = self.find_values_for_name(long_name) else {
            return Vec::new();
        };

        assert!(!vals.is_empty(), "Empty value lists not allowed");

        let mut out = Vec::with_capacity(vals.len());

        for val in vals {
            let ArgValue::String(s) = val else {
                panic!("Non-string value for arg '{long_name}'");
            };

            out.push(s.as_os_str());
        }

        out
    }

    /// Returns the [`str`] value for the argument with the given name.
    ///
    /// If the argument was not found, returns [`None`].
    /// If the argument was not UTF-8, returns [`None`].
    /// If the argument was not a string, panics.
    #[must_use]
    pub fn get_string(&self, long_name: &str) -> Option<&str> {
        let as_os_str = self.get_string_os(long_name)?;

        as_os_str.to_str()
    }

    /// Returns the [`str`] values for the argument with the given name
    ///
    /// Values are returned in order of appearance. Any non-UTF8
    /// values are skipped.
    ///
    /// If the argument was not found or had no UTF8 values, returns an empty [`Vec`].
    /// If the argument was not a string, panics.
    #[must_use]
    pub fn get_string_multiple(&self, long_name: &str) -> Vec<&str> {
        let as_os_strs = self.get_string_os_multiple(long_name);

        if as_os_strs.is_empty() {
            return Vec::new();
        }

        as_os_strs
            .into_iter()
            .filter_map(|val_os| val_os.to_str())
            .collect()
    }

    /// Returns the parsed `P` type value for the argument with the given name.
    ///
    /// If multiple values were given, the _last_ value is returned.
    ///
    /// If the argument was not found, returns [`None`].
    /// If the argument was not parsable, returns [`Err`].
    /// If the argument was not a string, panics.
    pub fn get_parsed<P: FromParsedArg>(
        &self,
        long_name: &str,
    ) -> Result<Option<P>, FromParsedArgErr<P::Error>> {
        let Some(val_os_str) = self.get_string_os(long_name) else {
            return Ok(None);
        };

        let parsed = P::from_osstr(val_os_str)?;

        Ok(Some(parsed))
    }

    /// Returns the parsed `P` type values for the argument with the given name.
    ///
    /// Values are returned in order of appearance.
    ///
    /// If the argument was not found, returns an empty [`Vec`].
    /// If the argument was not parsable, returns [`Err`].
    /// If any of the the arguments was not a string, panics.
    pub fn get_parsed_multiple<P: FromParsedArg>(
        &self,
        long_name: &str,
    ) -> Result<Vec<P>, FromParsedArgErr<P::Error>> {
        let vals_os_strs = self.get_string_os_multiple(long_name);

        vals_os_strs
            .into_iter()
            .map(|val_os_str| P::from_osstr(val_os_str))
            .collect()
    }
}

/// An error returned by an implementation of [`FromParsedArg`]
#[derive(Debug, derive_more::Display, derive_more::Error)]
pub enum FromParsedArgErr<E> {
    /// Parser does support [`OsStr`]
    #[display("The arg parser does not support non-utf8 input")]
    NeedsUtf8,

    /// Custom parser error
    #[display("{_0}")]
    Parser(E),
}

/// Trait implemented by types that can be parsed from a [`Parsed`] struct
pub trait FromParsedArg: Sized {
    /// The custom error of this parser
    type Error: Error;

    /// Parse from the given input string
    fn from_str(val: &str) -> Result<Self, FromParsedArgErr<Self::Error>>;

    /// Parse from the given input [`OsStr`]. Default implementation tries to
    /// convert to a [`str`] and forwards to [`Self::from_str`], and returns an
    /// error for non-UTF8
    #[inline]
    fn from_osstr(val: &OsStr) -> Result<Self, FromParsedArgErr<Self::Error>> {
        let Some(val_utf8) = val.to_str() else {
            return Err(FromParsedArgErr::NeedsUtf8);
        };

        Self::from_str(val_utf8)
    }
}

/// An argument value
#[derive(Debug, Clone, derive_more::Display)]
pub(crate) enum ArgValue {
    /// A boolean value
    #[display("{_0}")]
    Bool(bool),

    /// A string/catch-all value
    #[display("{}", &_0.to_string_lossy())]
    String(OsString),
}

impl Display for Parsed {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        assert_eq!(
            self.arg_list.len(),
            self.arg_vals.len(),
            "Length mismatch for keys and values"
        );

        let zipped = self
            .arg_list
            .iter()
            .zip(self.arg_vals.iter().map(Vec::as_slice));

        for (arg_name, arg_vals) in zipped {
            for arg_val in arg_vals {
                writeln!(f, "{arg_name}: {arg_val}")?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {}
