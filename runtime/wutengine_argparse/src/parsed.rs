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
    /// `source` and `values` must be the same length
    pub(crate) fn new(source: &ArgParser, values: Vec<Vec<ArgValue>>) -> Self {
        assert_eq!(
            source.known_args.len(),
            values.len(),
            "Value count mismatch"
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
    /// If the argument was found, but no value was given, returns `Some(false)`.
    /// If the argument was not a switch, panics.
    #[must_use]
    pub fn get_switch(&self, long_name: &str) -> Option<bool> {
        let vals = self.find_values_for_name(long_name)?;

        if vals.is_empty() {
            // No value, but we recognize the argument.
            // Default to `false`, meaning "switch not given".
            return Some(false);
        }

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

        if vals.is_empty() {
            return Vec::new();
        }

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
mod test {
    use core::num::ParseIntError;
    use std::ffi::OsStr;

    use crate::ArgParser;
    use crate::ArgType;
    use crate::FromParsedArg;
    use crate::FromParsedArgErr;
    use crate::test::expect_ok;
    use crate::test::parse_ok;

    /// A test type parsed from a decimal number
    #[derive(Debug, PartialEq, Eq)]
    struct Number(u32);

    impl FromParsedArg for Number {
        type Error = ParseIntError;

        fn from_str(val: &str) -> Result<Self, FromParsedArgErr<Self::Error>> {
            val.parse().map(Number).map_err(FromParsedArgErr::Parser)
        }
    }

    // ---- Registered arguments that weren't given ----

    /// A registered argument that wasn't given has no value, and parsing still succeeds
    #[test]
    fn registered_but_not_given() {
        let parsed = parse_ok(&["--name", "a"]);

        assert_eq!(parsed.get_switch("headless"), Some(false), "switch");
        assert_eq!(parsed.get_string("name"), Some("a"), "the given argument");
        assert_eq!(parsed.get_string_os("config"), None, "multiple, os string");
        assert_eq!(parsed.get_string("config"), None, "multiple, string");
        assert!(
            parsed.get_string_os_multiple("config").is_empty(),
            "multiple, os strings"
        );
        assert!(
            parsed.get_string_multiple("config").is_empty(),
            "multiple, strings"
        );
        assert_eq!(
            parsed
                .get_parsed::<Number>("config")
                .expect("no value to fail on"),
            None,
            "multiple, parsed"
        );
        assert!(
            parsed
                .get_parsed_multiple::<Number>("config")
                .expect("no value to fail on")
                .is_empty(),
            "multiple, all parsed"
        );
    }

    /// A parser without any registered arguments parses an empty argument list
    #[test]
    fn no_registered_arguments() {
        let parsed = expect_ok(
            ArgParser::new().parse(Vec::<&str>::new()),
            "nothing to fail on",
        );

        assert_eq!(parsed.get_switch("headless"), None, "nothing registered");
        assert_eq!(parsed.to_string(), "", "nothing to display");
    }

    // ---- Lookup by name ----

    /// Getters for names that were never registered give nothing instead of panicking
    #[test]
    fn unregistered_names() {
        let parsed = parse_ok(&["--headless", "-v", "--name", "a", "-c", "x"]);

        assert_eq!(parsed.get_switch("nope"), None, "switch");
        assert_eq!(parsed.get_string("nope"), None, "string");
        assert_eq!(parsed.get_string_os("nope"), None, "os string");
        assert!(parsed.get_string_multiple("nope").is_empty(), "strings");
        assert!(
            parsed.get_string_os_multiple("nope").is_empty(),
            "os strings"
        );
        assert_eq!(
            parsed
                .get_parsed::<Number>("nope")
                .expect("no value to fail on"),
            None,
            "parsed"
        );
        assert!(
            parsed
                .get_parsed_multiple::<Number>("nope")
                .expect("no value to fail on")
                .is_empty(),
            "all parsed"
        );
    }

    /// Getters look arguments up by their long name only, not by their short name
    #[test]
    fn lookup_by_long_name_only() {
        let parsed = parse_ok(&["-v", "-n", "a", "-c", "x"]);

        assert_eq!(
            parsed.get_switch("verbose"),
            Some(true),
            "switch by long name"
        );
        assert_eq!(parsed.get_switch("v"), None, "switch by short name");
        assert_eq!(parsed.get_string("name"), Some("a"), "single by long name");
        assert_eq!(parsed.get_string("n"), None, "single by short name");
        assert!(
            parsed.get_string_multiple("c").is_empty(),
            "multiple by short name"
        );
    }

    // ---- Values ----

    /// The single getters give the last value, the multiple getters every value in order
    #[test]
    fn single_and_multiple_getters() {
        let parsed = parse_ok(&["-c", "a", "-c", "b", "-c", "c"]);

        assert_eq!(parsed.get_string("config"), Some("c"), "last string");
        assert_eq!(
            parsed.get_string_os("config"),
            Some(OsStr::new("c")),
            "last os string"
        );
        assert_eq!(
            parsed.get_string_multiple("config"),
            ["a", "b", "c"],
            "all strings"
        );
        assert_eq!(
            parsed.get_string_os_multiple("config"),
            [OsStr::new("a"), OsStr::new("b"), OsStr::new("c")],
            "all os strings"
        );
    }

    /// A value that isn't valid UTF-8 is there as an `OsStr`, but not as a `str`
    #[cfg(any(unix, windows))]
    #[test]
    fn invalid_utf8_values() {
        let bad = crate::test::with_invalid_utf8("path");

        let parsed = expect_ok(
            crate::test::parser().parse([
                "--name".into(),
                bad.clone(),
                "-c".into(),
                "good".into(),
                "-c".into(),
                bad.clone(),
            ]),
            "valid arguments",
        );

        assert_eq!(
            parsed.get_string_os("name"),
            Some(bad.as_os_str()),
            "os string"
        );
        assert_eq!(parsed.get_string("name"), None, "string");
        assert_eq!(
            parsed.get_string_os_multiple("config"),
            [OsStr::new("good"), bad.as_os_str()],
            "all os strings"
        );
        assert_eq!(
            parsed.get_string_multiple("config"),
            ["good"],
            "only the valid UTF-8 strings"
        );
        assert!(
            matches!(
                parsed.get_parsed::<Number>("name"),
                Err(FromParsedArgErr::NeedsUtf8)
            ),
            "parsing needs UTF-8"
        );
    }

    // ---- Type mismatches ----

    /// Asking for a switch's value as a string panics
    #[test]
    #[should_panic(expected = "Non-string value for arg 'headless'")]
    fn string_of_switch_panics() {
        _ = parse_ok(&["--headless"]).get_string("headless");
    }

    /// Asking for a string argument's value as a switch panics
    #[test]
    #[should_panic(expected = "Non-bool value for switch 'name'")]
    fn switch_of_string_panics() {
        _ = parse_ok(&["--name", "a"]).get_switch("name");
    }

    /// Asking for all of a switch's values as strings panics
    #[test]
    #[should_panic(expected = "Non-string value for arg 'verbose'")]
    fn strings_of_switch_panics() {
        _ = parse_ok(&["-v", "-v"]).get_string_multiple("verbose");
    }

    // ---- FromParsedArg ----

    /// `get_parsed` parses the last value with the type's `from_str`
    #[test]
    fn get_parsed() {
        let parsed = parse_ok(&["--name", "12", "--name", "34"]);

        assert_eq!(
            parsed.get_parsed::<Number>("name").expect("valid number"),
            Some(Number(34)),
            "last value"
        );
    }

    /// `get_parsed` passes the type's own parse error on
    #[test]
    fn get_parsed_error() {
        let parsed = parse_ok(&["--name", "twelve"]);

        assert!(
            matches!(
                parsed.get_parsed::<Number>("name"),
                Err(FromParsedArgErr::Parser(_))
            ),
            "parse error"
        );
    }

    /// `get_parsed_multiple` parses every value in order
    #[test]
    fn get_parsed_multiple() {
        let parsed = parse_ok(&["-c", "1", "-c", "2", "--config=3"]);

        assert_eq!(
            parsed
                .get_parsed_multiple::<Number>("config")
                .expect("valid numbers"),
            [Number(1), Number(2), Number(3)],
            "all values"
        );
    }

    /// `get_parsed_multiple` fails if any one value fails to parse
    #[test]
    fn get_parsed_multiple_error() {
        let parsed = parse_ok(&["-c", "1", "-c", "two", "-c", "3"]);

        assert!(
            matches!(
                parsed.get_parsed_multiple::<Number>("config"),
                Err(FromParsedArgErr::Parser(_))
            ),
            "parse error"
        );
    }

    /// The error displays the custom error's message, or the UTF-8 requirement
    #[test]
    fn from_parsed_arg_err_display() {
        let parse_err = "x".parse::<u32>().expect_err("not a number");
        let expected = parse_err.to_string();

        assert_eq!(
            FromParsedArgErr::Parser(parse_err).to_string(),
            expected,
            "custom error"
        );
        assert_eq!(
            FromParsedArgErr::<ParseIntError>::NeedsUtf8.to_string(),
            "The arg parser does not support non-utf8 input",
            "UTF-8 needed"
        );
    }

    // ---- Display ----

    /// Display lists one line per value, in registration order, then command-line order within one argument
    #[test]
    fn display() {
        let mut parser = ArgParser::new();
        parser
            .add_arg("headless", ArgType::Switch)
            .expect("Arg has no clash");
        parser
            .add_arg(("config", 'c'), ArgType::KeyVal)
            .expect("Arg has no clash");
        parser
            .add_arg(("name", 'n'), ArgType::KeyVal)
            .expect("Arg has no clash");

        let parsed = expect_ok(
            parser.parse(["-n", "game", "-c", "a=1", "--headless", "-c", "b=2"]),
            "valid arguments",
        );

        assert_eq!(
            parsed.to_string(),
            "--headless: true\n--config/-c: a=1\n--config/-c: b=2\n--name/-n: game\n",
            "display"
        );
    }
}
