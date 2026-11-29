//! The actual parsing implementation for an [`ArgParser`](crate::ArgParser)

use core::iter::Peekable;
use std::ffi::OsStr;
use std::ffi::OsString;

use crate::ArgParser;
use crate::ArgType;
use crate::ArgValue;
use crate::KeyName;
use crate::ParseErr;
use crate::Parsed;

/// Implementation for [`Self::parse`] to prevent excessive codegen
pub(super) fn parse_full(parser: &ArgParser, args: Vec<OsString>) -> (Parsed, Vec<ParseErr>) {
    profiling::function_scope!();

    let mut parsed_vals: Vec<Vec<ArgValue>> = vec![Vec::new(); parser.known_args.len()];

    let mut errors = Vec::new();

    let mut arg_iter = args.into_iter().peekable();

    while let Some(arg) = arg_iter.next() {
        profiling::scope!("parse one arg");

        // First we check if the key can be parsed
        let (key, val) = match parse_key(&arg) {
            Ok(kv) => kv,
            Err(e) => {
                errors.push(e);
                continue;
            }
        };

        // Next, we check if the parsed key is one of our registered
        // arguments
        let Some((arg_index, arg_type)) = parser.find_arg(key) else {
            errors.push(ParseErr::UnknownKey(key.to_string()));
            continue;
        };

        // Now we know the key is valid and known, we'll get the value for it
        match parse_single_arg(&key, arg_type, val.map(OsStr::to_owned), &mut arg_iter) {
            Ok(val) => {
                parsed_vals[arg_index].push(val);
            }
            Err(e) => {
                errors.push(e);
            }
        }
    }

    (Parsed::new(parser, parsed_vals), errors)
}

fn parse_single_arg(
    key: &KeyName,
    arg_type: ArgType,
    val: Option<OsString>,
    next: &mut Peekable<impl Iterator<Item = OsString>>,
) -> Result<ArgValue, ParseErr> {
    match arg_type {
        ArgType::Switch => parse_single_bool_arg(val, next),
        ArgType::KeyVal => parse_single_keyval_arg(key, val, next),
    }
}

fn parse_single_bool_arg(
    val: Option<OsString>,
    next: &mut Peekable<impl Iterator<Item = OsString>>,
) -> Result<ArgValue, ParseErr> {
    //  We accept no values, and boolean-parsable values.

    if let Some(val) = val {
        // The key itself had a value, like `--switch=true`
        // This must be valid

        let result = if let Some(as_bool) = get_as_boolean_val(&val) {
            Ok(ArgValue::Bool(as_bool))
        } else {
            Err(ParseErr::InvalidBool(val))
        };

        return result;
    }

    // We attempt to get the next value of the iterator, but only if it's actually parsable
    // as a bool. Otherwise, we'll leave it alone
    match next.next_if_map(|item| get_as_boolean_val(&item).ok_or(item)) {
        Some(next_as_bool) => {
            // We parsed the next value as a bool succesfully, and consumed it
            Ok(ArgValue::Bool(next_as_bool))
        }
        None => {
            // Empty, which is interpreted as `true`
            Ok(ArgValue::Bool(true))
        }
    }
}

fn parse_single_keyval_arg(
    key: &KeyName,
    val: Option<OsString>,
    next: &mut Peekable<impl Iterator<Item = OsString>>,
) -> Result<ArgValue, ParseErr> {
    // String arguments allow any value for now. They'll be parsed to more
    // specific types later
    if let Some(val) = val {
        return Ok(ArgValue::String(val));
    }

    // The value might be in the next argument (`--key val`), so we'll grab it
    // if it's not a key itself (`--key --not_a_val`)
    match next.next_if(|item| parse_key(item).is_err()) {
        Some(next_as_val) => {
            // We parsed the next value as a bool succesfully, and consumed it
            Ok(ArgValue::String(next_as_val))
        }
        None => {
            // A value must be given for non-switch arg types
            Err(ParseErr::MissingValue(key.to_string()))
        }
    }
}

/// Attempts to parse the given string as a boolean value
fn get_as_boolean_val(v: &OsStr) -> Option<bool> {
    const KNOWN: [(&str, bool); 8] = [
        ("y", true),
        ("n", false),
        ("yes", true),
        ("no", false),
        ("1", true),
        ("0", false),
        ("true", true),
        ("false", false),
    ];

    let Some(as_str) = v.to_str() else {
        return None; // All the values we can parse here are UTF-8
    };

    for (known_bool_str, bool_val) in KNOWN {
        if as_str.eq_ignore_ascii_case(known_bool_str) {
            return Some(bool_val);
        }
    }

    None
}

fn parse_key(key: &OsStr) -> Result<(KeyName<'_>, Option<&OsStr>), ParseErr> {
    let (key_split, val) = split_on_equals(key);

    let Some(key_utf8) = key_split.to_str() else {
        return Err(ParseErr::KeyNonUtf8(key_split.to_owned()));
    };

    let Some(key_name) = get_key_name(key_utf8) else {
        return Err(ParseErr::KeyExpected(key.to_owned()));
    };

    Ok((key_name, val))
}

fn split_on_equals(s: &OsStr) -> (&OsStr, Option<&OsStr>) {
    const DELIMITER: u8 = b'=';

    let bytes = s.as_encoded_bytes();

    if let Some(delimiter_pos) = bytes.iter().position(|byte| *byte == DELIMITER) {
        let (key, delim_val) = bytes.split_at(delimiter_pos);
        let val = &delim_val[1..]; // Strip delimiter itself

        // SAFETY: OsStr is an "unspecified superset of UTF-8", and thus
        // also of ascii. This means that splitting on the `=` ascii char
        // leaves us with two valid halves of the same unspecified encoding
        let key = unsafe { OsStr::from_encoded_bytes_unchecked(key) };

        // SAFETY: Same as above
        let val = unsafe { OsStr::from_encoded_bytes_unchecked(val) };

        (key, Some(val))
    } else {
        (s, None)
    }
}

fn get_key_name(s: &str) -> Option<KeyName<'_>> {
    if let Some(name) = s.strip_prefix("--") {
        if name.is_empty() {
            None
        } else {
            Some(KeyName::Long(name))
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

#[cfg(test)]
mod test {
    use std::ffi::OsStr;
    use std::ffi::OsString;

    use super::get_as_boolean_val;
    use super::get_key_name;
    use super::parse_key;
    use super::split_on_equals;
    use crate::KeyName;
    use crate::ParseErr;
    #[cfg(any(unix, windows))]
    use crate::test::expect_errors;
    use crate::test::expect_ok;
    use crate::test::parse_errors;
    use crate::test::parse_ok;
    use crate::test::parser;

    // ---- split_on_equals ----

    /// Without an `=`, the whole string is the key and there is no value
    #[test]
    fn split_no_delimiter() {
        assert_eq!(
            split_on_equals(OsStr::new("--key")),
            (OsStr::new("--key"), None),
            "split"
        );
    }

    /// One `=` splits into the part before and the part after, without the `=` itself
    #[test]
    fn split_one_delimiter() {
        assert_eq!(
            split_on_equals(OsStr::new("--key=value")),
            (OsStr::new("--key"), Some(OsStr::new("value"))),
            "split"
        );
    }

    /// Only the first `=` splits; later ones stay in the value
    #[test]
    fn split_first_delimiter_only() {
        assert_eq!(
            split_on_equals(OsStr::new("--config=window.title=a=b")),
            (OsStr::new("--config"), Some(OsStr::new("window.title=a=b"))),
            "split"
        );
    }

    /// An `=` at either end gives an empty key or an empty value, not a missing one
    #[test]
    fn split_empty_parts() {
        assert_eq!(
            split_on_equals(OsStr::new("--key=")),
            (OsStr::new("--key"), Some(OsStr::new(""))),
            "trailing ="
        );
        assert_eq!(
            split_on_equals(OsStr::new("=value")),
            (OsStr::new(""), Some(OsStr::new("value"))),
            "leading ="
        );
    }

    /// Splitting keeps invalid UTF-8 after the `=` intact in the value
    #[cfg(any(unix, windows))]
    #[test]
    fn split_invalid_utf8_value() {
        let arg = crate::test::with_invalid_utf8("--key=");
        let expected_val = crate::test::with_invalid_utf8("");

        assert_eq!(
            split_on_equals(&arg),
            (OsStr::new("--key"), Some(expected_val.as_os_str())),
            "split"
        );
    }

    // ---- get_key_name ----

    /// `--name` is a long key and `-n` a short key, both without their dashes
    #[test]
    fn key_name_valid() {
        assert_eq!(
            get_key_name("--headless"),
            Some(KeyName::Long("headless")),
            "long"
        );
        assert_eq!(get_key_name("-c"), Some(KeyName::Short('c')), "short");
    }

    /// Strings that aren't a long or a single-character short key are not keys
    #[test]
    fn key_name_invalid() {
        for not_a_key in ["", "value", "--", "-", "-ab", "a-b", "a--b"] {
            assert_eq!(get_key_name(not_a_key), None, "{not_a_key:?}");
        }
    }

    // ---- get_as_boolean_val ----

    /// Every accepted spelling of a boolean, in lower case
    #[test]
    fn boolean_words() {
        let cases = [
            ("y", true),
            ("yes", true),
            ("1", true),
            ("true", true),
            ("n", false),
            ("no", false),
            ("0", false),
            ("false", false),
        ];

        for (word, expected) in cases {
            assert_eq!(
                get_as_boolean_val(OsStr::new(word)),
                Some(expected),
                "{word:?}"
            );
        }
    }

    /// Boolean words are accepted in any ASCII case
    #[test]
    fn boolean_words_case_insensitive() {
        let cases = [
            ("Y", true),
            ("YES", true),
            ("True", true),
            ("fAlSe", false),
            ("NO", false),
        ];

        for (word, expected) in cases {
            assert_eq!(
                get_as_boolean_val(OsStr::new(word)),
                Some(expected),
                "{word:?}"
            );
        }
    }

    /// Anything else is not a boolean, including empty strings and words with extra characters
    #[test]
    fn boolean_words_rejected() {
        for word in [
            "", "2", "-1", "on", "off", "maybe", "yess", " true", "true ", "t", "f",
        ] {
            assert_eq!(get_as_boolean_val(OsStr::new(word)), None, "{word:?}");
        }
    }

    /// Invalid UTF-8 is never a boolean
    #[cfg(any(unix, windows))]
    #[test]
    fn boolean_invalid_utf8() {
        assert_eq!(
            get_as_boolean_val(&crate::test::with_invalid_utf8("true")),
            None,
            "true followed by invalid UTF-8"
        );
    }

    // ---- parse_key ----

    /// A key with and without an attached value
    #[test]
    fn parse_key_valid() {
        let (key, val) = parse_key(OsStr::new("--name=value")).expect("valid key");
        assert_eq!(key, KeyName::Long("name"), "key with value");
        assert_eq!(val, Some(OsStr::new("value")), "attached value");

        let (key, val) = parse_key(OsStr::new("-n")).expect("valid key");
        assert_eq!(key, KeyName::Short('n'), "key without value");
        assert_eq!(val, None, "no attached value");
    }

    /// A value where a key was expected is an error that holds the whole argument
    #[test]
    fn parse_key_not_a_key() {
        let err = parse_key(OsStr::new("value=1")).expect_err("not a key");

        assert!(
            matches!(&err, ParseErr::KeyExpected(arg) if arg == "value=1"),
            "got {err:?}"
        );
    }

    /// A key that isn't valid UTF-8 is an error that holds the key part
    #[cfg(any(unix, windows))]
    #[test]
    fn parse_key_invalid_utf8() {
        let arg = crate::test::with_invalid_utf8("--key");
        let err = parse_key(&arg).expect_err("invalid key");

        assert!(
            matches!(&err, ParseErr::KeyNonUtf8(key) if *key == arg),
            "got {err:?}"
        );
    }

    // ---- Whole parses: inputs ----

    /// No arguments at all parse fine
    #[test]
    fn empty_input() {
        let parsed = parse_ok(&[]);

        assert_eq!(
            parsed.get_switch("headless"),
            Some(false),
            "switch not given"
        );
        assert_eq!(parsed.get_string("name"), None, "single not given");
        assert!(
            parsed.get_string_multiple("config").is_empty(),
            "multiple not given"
        );
    }

    /// `parse` accepts the usual argument collections: arrays, `Vec<String>`, `Vec<OsString>` and iterators
    #[test]
    fn input_collection_types() {
        let parser = parser();

        let from_array = expect_ok(parser.parse(["--name", "a"]), "array of &str");
        let from_strings = expect_ok(
            parser.parse(vec![String::from("--name"), String::from("a")]),
            "Vec<String>",
        );
        let from_os_strings = expect_ok(
            parser.parse(vec![OsString::from("--name"), OsString::from("a")]),
            "Vec<OsString>",
        );
        let from_iter = expect_ok(parser.parse("--name a".split(' ')), "iterator of &str");

        for parsed in [from_array, from_strings, from_os_strings, from_iter] {
            assert_eq!(parsed.get_string("name"), Some("a"), "{parsed:?}");
        }
    }

    // ---- Whole parses: switches ----

    /// A bare switch is `true`, given by long or short name
    #[test]
    fn switch_bare() {
        let parsed = parse_ok(&["--headless", "-v"]);

        assert_eq!(parsed.get_switch("headless"), Some(true), "long");
        assert_eq!(parsed.get_switch("verbose"), Some(true), "short");
    }

    /// A switch takes a boolean value attached with `=`, or as the next argument
    #[test]
    fn switch_with_value() {
        let cases: [(&[&str], bool); 8] = [
            (&["--headless=true"], true),
            (&["--headless=false"], false),
            (&["--headless", "true"], true),
            (&["--headless", "0"], false),
            (&["--headless", "NO"], false),
            (&["-v=n"], false),
            (&["-v", "yes"], true),
            (&["-v", "false"], false),
        ];

        for (args, expected) in cases {
            let parsed = parse_ok(args);
            let switch = if args[0].starts_with("--") {
                "headless"
            } else {
                "verbose"
            };

            assert_eq!(parsed.get_switch(switch), Some(expected), "{args:?}");
        }
    }

    /// A switch followed by another key doesn't take that key as its value
    #[test]
    fn switch_followed_by_key() {
        let parsed = parse_ok(&["--headless", "-v", "--name", "a"]);

        assert_eq!(parsed.get_switch("headless"), Some(true), "first switch");
        assert_eq!(parsed.get_switch("verbose"), Some(true), "second switch");
        assert_eq!(parsed.get_string("name"), Some("a"), "following single");
    }

    /// A switch leaves a following non-boolean argument alone, which then fails as a stray value
    #[test]
    fn switch_does_not_take_non_boolean() {
        let errors = parse_errors(&["--headless", "maybe"]);

        assert_eq!(errors.len(), 1, "one error: {errors:?}");
        assert!(
            matches!(&errors[0], ParseErr::KeyExpected(arg) if arg == "maybe"),
            "got {errors:?}"
        );
    }

    /// An attached value that isn't a boolean is an error, including an empty one
    #[test]
    fn switch_invalid_attached_value() {
        for (arg, value) in [
            ("--headless=maybe", "maybe"),
            ("--headless=", ""),
            ("-v=2", "2"),
        ] {
            let errors = parse_errors(&[arg]);

            assert_eq!(errors.len(), 1, "one error for {arg:?}: {errors:?}");
            assert!(
                matches!(&errors[0], ParseErr::InvalidBool(val) if val == value),
                "{arg:?} gave {errors:?}"
            );
        }
    }

    /// A switch given more than once keeps its last value
    #[test]
    fn switch_last_wins() {
        let parsed = parse_ok(&["--headless", "--headless=false"]);
        assert_eq!(
            parsed.get_switch("headless"),
            Some(false),
            "true, then false"
        );

        let parsed = parse_ok(&["-v", "0", "--verbose"]);
        assert_eq!(
            parsed.get_switch("verbose"),
            Some(true),
            "short false, then long bare"
        );
    }

    // ---- Whole parses: values ----

    /// A value can follow its key after a space or an `=`, for long and short names
    #[test]
    fn value_forms() {
        let cases: [&[&str]; 4] = [
            &["--name", "game"],
            &["--name=game"],
            &["-n", "game"],
            &["-n=game"],
        ];

        for args in cases {
            assert_eq!(parse_ok(args).get_string("name"), Some("game"), "{args:?}");
        }
    }

    /// A value keeps any `=` and spaces it contains, in both the separate and the attached form
    #[test]
    fn value_keeps_equals_and_spaces() {
        let parsed = parse_ok(&["-c", "window.title=My Game", "--config=a=b"]);

        assert_eq!(
            parsed.get_string_multiple("config"),
            ["window.title=My Game", "a=b"],
            "values"
        );
    }

    /// `--name=` gives an empty value, not a missing one
    #[test]
    fn value_empty_attached() {
        assert_eq!(
            parse_ok(&["--name="]).get_string("name"),
            Some(""),
            "empty value"
        );
    }

    /// A lone `-` is not a key, so it is taken as a value
    #[test]
    fn value_single_dash() {
        assert_eq!(
            parse_ok(&["--name", "-"]).get_string("name"),
            Some("-"),
            "dash value"
        );
    }

    /// A boolean-looking value is kept as a string for non-switch arguments
    #[test]
    fn value_boolean_word_is_string() {
        assert_eq!(
            parse_ok(&["--name", "true"]).get_string("name"),
            Some("true"),
            "string value"
        );
    }

    /// A single argument given more than once keeps its last value, whichever name is used
    #[test]
    fn single_last_wins() {
        let cases: [&[&str]; 3] = [
            &["--name", "a", "--name", "b"],
            &["-n", "a", "--name", "b"],
            &["--name", "a", "-n=b"],
        ];

        for args in cases {
            assert_eq!(parse_ok(args).get_string("name"), Some("b"), "{args:?}");
        }
    }

    /// A multiple argument keeps every value in command-line order, mixing long and short names
    #[test]
    fn multiple_keeps_order() {
        let parsed = parse_ok(&[
            "-c",
            "a=1",
            "--config",
            "b=2",
            "--headless",
            "-c=c=3",
            "--config=d=4",
        ]);

        assert_eq!(
            parsed.get_string_multiple("config"),
            ["a=1", "b=2", "c=3", "d=4"],
            "values in order"
        );
    }

    /// A value argument at the end, or followed by another key, is missing its value
    #[test]
    fn missing_value() {
        for args in [
            &["--name"][..],
            &["-n"],
            &["--name", "--headless"],
            &["-c", "-v"],
        ] {
            let errors = parse_errors(args);

            assert_eq!(errors.len(), 1, "one error for {args:?}: {errors:?}");
            assert!(
                matches!(&errors[0], ParseErr::MissingValue(key) if key == args[0]),
                "{args:?} gave {errors:?}"
            );
        }
    }

    // ---- Whole parses: errors ----

    /// Unregistered keys are errors that name the key as given
    #[test]
    fn unknown_keys() {
        for key in ["--nope", "-x", "--h", "-h", "--Headless"] {
            let errors = parse_errors(&[key]);

            assert_eq!(errors.len(), 1, "one error for {key:?}: {errors:?}");
            assert!(
                matches!(&errors[0], ParseErr::UnknownKey(k) if k == key),
                "{key:?} gave {errors:?}"
            );
        }
    }

    /// Arguments that can't be keys, where a key is expected, are errors holding the whole argument
    #[test]
    fn not_a_key() {
        for arg in ["value", "--", "-", "-ab", "--=x", "=x"] {
            let errors = parse_errors(&[arg]);

            assert_eq!(errors.len(), 1, "one error for {arg:?}: {errors:?}");
            assert!(
                matches!(&errors[0], ParseErr::KeyExpected(a) if a == arg),
                "{arg:?} gave {errors:?}"
            );
        }
    }

    /// Parsing doesn't stop at the first error: every error is collected, in order, and the valid
    /// arguments in between are still parsed
    #[test]
    fn errors_are_collected() {
        let (parsed, errors) =
            parser().parse(["--nope", "--headless=maybe", "--name", "a", "stray", "-c"]);

        assert_eq!(
            parsed.get_string("name"),
            Some("a"),
            "valid argument between errors"
        );
        assert_eq!(
            parsed.get_switch("headless"),
            Some(false),
            "switch with an invalid value counts as not given"
        );

        assert_eq!(errors.len(), 4, "four errors: {errors:?}");
        assert!(
            matches!(&errors[0], ParseErr::UnknownKey(k) if k == "--nope"),
            "{errors:?}"
        );
        assert!(
            matches!(&errors[1], ParseErr::InvalidBool(v) if v == "maybe"),
            "{errors:?}"
        );
        assert!(
            matches!(&errors[2], ParseErr::KeyExpected(a) if a == "stray"),
            "{errors:?}"
        );
        assert!(
            matches!(&errors[3], ParseErr::MissingValue(k) if k == "-c"),
            "{errors:?}"
        );
    }

    // ---- Whole parses: invalid UTF-8 ----

    /// A value that isn't valid UTF-8 is kept as is, given separately or attached
    #[cfg(any(unix, windows))]
    #[test]
    fn invalid_utf8_values() {
        let value = crate::test::with_invalid_utf8("path");
        let attached = crate::test::with_invalid_utf8("--name=path");

        let parsed = expect_ok(
            parser().parse([OsString::from("--name"), value.clone()]),
            "separate value",
        );
        assert_eq!(
            parsed.get_string_os("name"),
            Some(value.as_os_str()),
            "separate"
        );

        let parsed = expect_ok(parser().parse([attached]), "attached value");
        assert_eq!(
            parsed.get_string_os("name"),
            Some(value.as_os_str()),
            "attached"
        );
    }

    /// A key that isn't valid UTF-8 is an error
    #[cfg(any(unix, windows))]
    #[test]
    fn invalid_utf8_key() {
        let key = crate::test::with_invalid_utf8("--name");

        let errors = expect_errors(parser().parse([key.clone()]), "invalid key");

        assert_eq!(errors.len(), 1, "one error: {errors:?}");
        assert!(
            matches!(&errors[0], ParseErr::KeyNonUtf8(k) if *k == key),
            "got {errors:?}"
        );
    }

    /// A switch doesn't take a following argument that isn't valid UTF-8
    #[cfg(any(unix, windows))]
    #[test]
    fn invalid_utf8_after_switch() {
        let stray = crate::test::with_invalid_utf8("");

        let errors = expect_errors(
            parser().parse([OsString::from("--headless"), stray]),
            "stray argument",
        );

        assert_eq!(errors.len(), 1, "one error: {errors:?}");
    }
}
