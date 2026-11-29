//! Argument name parsing and types

use core::fmt;
use core::fmt::Display;
use core::fmt::Formatter;

use crate::KeyName;

/// The name of an argument
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArgName {
    /// The long name, like `--key`, without the `--` prefix
    pub(crate) long: String,

    /// The short name, like `-k`, without the `-` prefix
    /// If not given, only the long name will be expected
    pub(crate) short: Option<char>,
}

impl Display for ArgName {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.short {
            Some(sh) => write!(f, "--{}/-{}", self.long, sh),
            None => {
                write!(f, "--{}", self.long)
            }
        }
    }
}

impl ArgName {
    /// Create a new argument name with the given long name, and an optional short name.
    /// Long names are trimmed.
    ///
    /// Long names must be valid according to [`is_valid_long_name`],
    /// and short names, if given, according to [`is_valid_short_name`]
    pub fn new(long: impl AsRef<str>, short: Option<char>) -> Option<Self> {
        let long = long.as_ref().trim();

        if !is_valid_long_name(long) {
            return None;
        }

        if let Some(short) = short
            && !is_valid_short_name(short)
        {
            return None;
        }

        Some(Self {
            long: long.to_string(),
            short,
        })
    }

    /// Returns whether the given key name would match this argument name
    pub(crate) fn key_matches(&self, key: KeyName) -> bool {
        match key {
            KeyName::Long(key_long) => self.long.as_str() == key_long,
            KeyName::Short(key_sh) => self.short.is_some_and(|my_sh| my_sh == key_sh),
        }
    }
}

impl From<&str> for ArgName {
    #[inline]
    fn from(value: &str) -> Self {
        Self::new(value, None).expect("Invalid argument long name")
    }
}

impl From<(&str, char)> for ArgName {
    #[inline]
    fn from((long, short): (&str, char)) -> Self {
        Self::new(long, Some(short)).expect("Invalid argument name")
    }
}

impl From<(&str, Option<char>)> for ArgName {
    #[inline]
    fn from((long, short): (&str, Option<char>)) -> Self {
        Self::new(long, short).expect("Invalid argument name")
    }
}

/// Whether `long` is a valid long argument name: an ASCII lowercase letter, followed by any number of ASCII lowercase
/// letters, digits, `-` or `_`
#[must_use]
#[inline]
pub fn is_valid_long_name(long: &str) -> bool {
    let mut chars = long.chars();

    let Some(first) = chars.next() else {
        // Empty
        return false;
    };

    first.is_ascii_lowercase()
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Whether `short` is a valid short argument name: one ASCII letter, lower or uppercase
#[must_use]
#[inline]
pub fn is_valid_short_name(short: char) -> bool {
    short.is_ascii_alphabetic()
}

#[cfg(test)]
mod test {
    use crate::ArgName;
    use crate::arg_name::is_valid_short_name;
    use crate::is_valid_long_name;

    #[test]
    fn short_names_accepted() {
        for ascii_byte in b'a'..=b'z' {
            let c = ascii_byte as char;

            assert!(is_valid_short_name(c));
        }

        for ascii_byte in b'A'..=b'Z' {
            let c = ascii_byte as char;

            assert!(is_valid_short_name(c));
        }
    }

    #[test]
    fn short_names_rejected() {
        // Just a small set for now. We can add more if we ever encounter bugs
        assert!(!is_valid_short_name('-'));
        assert!(!is_valid_short_name('_'));
        assert!(!is_valid_short_name(' '));
        assert!(!is_valid_short_name('!'));
    }

    #[test]
    fn long_names_accepted() {
        assert!(is_valid_long_name("headless"));
        assert!(is_valid_long_name("head-less"));
        assert!(is_valid_long_name("head_less"));
        assert!(is_valid_long_name("head-le55"));
        assert!(is_valid_long_name("head_-le55"));
    }

    #[test]
    fn long_names_trimmed() {
        assert_eq!(
            ArgName::new("longname", Some('l')),
            ArgName::new("  longname     ", Some('l'))
        );
    }

    #[test]
    fn long_names_rejected() {
        assert!(!is_valid_long_name("-headless"));
        assert!(!is_valid_long_name("---headless"));
        assert!(!is_valid_long_name("_headless"));
        assert!(!is_valid_long_name("___headless"));
        assert!(!is_valid_long_name("5headless"));
        assert!(!is_valid_long_name("++headless"));
    }
}
