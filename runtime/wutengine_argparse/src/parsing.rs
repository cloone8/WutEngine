//! The actual parsing implementation for an [`ArgParser`](crate::ArgParser)

use core::iter::Peekable;
use std::ffi::OsStr;
use std::ffi::OsString;

use crate::ArgParser;
use crate::ArgType;
use crate::ArgValue;
use crate::KeyName;
use crate::ParseErr;
use crate::ParseErrors;
use crate::Parsed;

/// Implementation for [`Self::parse`] to prevent excessive codegen
pub(super) fn parse_full(parser: &ArgParser, args: Vec<OsString>) -> Result<Parsed, ParseErrors> {
    let mut parsed_vals: Vec<Vec<ArgValue>> = vec![Vec::new(); parser.known_args.len()];

    let mut errors = ParseErrors::new();

    let mut arg_iter = args.into_iter().peekable();

    while let Some(arg) = arg_iter.next() {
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

    if errors.is_empty() {
        Ok(Parsed::new(parser, parsed_vals))
    } else {
        Err(errors)
    }
}

fn parse_single_arg(
    key: &KeyName,
    arg_type: ArgType,
    val: Option<OsString>,
    next: &mut Peekable<impl Iterator<Item = OsString>>,
) -> Result<ArgValue, ParseErr> {
    match arg_type {
        ArgType::Switch => parse_single_bool_arg(val, next),
        ArgType::Single | ArgType::Multiple => parse_single_string_arg(key, val, next),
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

fn parse_single_string_arg(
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
            Ok(ArgValue::String(next_as_val.clone()))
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
mod test {}
