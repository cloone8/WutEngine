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
    use crate::KeyName;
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

    /// Long names are lowercase only, may not be empty and may not contain whitespace or other punctuation
    #[test]
    fn long_names_rejected_characters() {
        assert!(!is_valid_long_name(""), "empty");
        assert!(!is_valid_long_name("Headless"), "uppercase first letter");
        assert!(!is_valid_long_name("headLess"), "uppercase later letter");
        assert!(!is_valid_long_name("head less"), "inner space");
        assert!(!is_valid_long_name("head.less"), "dot");
        assert!(!is_valid_long_name("head=less"), "equals sign");
        assert!(!is_valid_long_name("hëadless"), "non-ASCII letter");
    }

    /// Short names outside ASCII are rejected, as are digits
    #[test]
    fn short_names_rejected_non_ascii_and_digits() {
        assert!(!is_valid_short_name('ë'), "non-ASCII letter");
        assert!(!is_valid_short_name('1'), "digit");
        assert!(!is_valid_short_name('='), "equals sign");
    }

    /// `ArgName::new` returns `None` for an invalid long or short name, and a name for valid ones
    #[test]
    fn new_validates_both_names() {
        assert!(
            ArgName::new("config", Some('c')).is_some(),
            "valid long and short"
        );
        assert!(
            ArgName::new("config", None).is_some(),
            "valid long, no short"
        );
        assert!(ArgName::new("Config", Some('c')).is_none(), "invalid long");
        assert!(ArgName::new("config", Some('-')).is_none(), "invalid short");
        assert!(
            ArgName::new("   ", None).is_none(),
            "whitespace only long name"
        );
    }

    /// The `From` conversions build the same name as `ArgName::new`
    #[test]
    fn from_conversions_match_new() {
        assert_eq!(
            ArgName::from("headless"),
            ArgName::new("headless", None).unwrap(),
            "from &str"
        );
        assert_eq!(
            ArgName::from(("config", 'c')),
            ArgName::new("config", Some('c')).unwrap(),
            "from (&str, char)"
        );
        assert_eq!(
            ArgName::from(("config", Some('c'))),
            ArgName::new("config", Some('c')).unwrap(),
            "from (&str, Some(char))"
        );
        assert_eq!(
            ArgName::from(("config", None)),
            ArgName::new("config", None).unwrap(),
            "from (&str, None)"
        );
    }

    /// Converting an invalid long name with `From` panics
    #[test]
    #[should_panic(expected = "Invalid argument long name")]
    fn from_str_invalid_panics() {
        _ = ArgName::from("Not valid");
    }

    /// Converting an invalid short name with `From` panics
    #[test]
    #[should_panic(expected = "Invalid argument name")]
    fn from_tuple_invalid_short_panics() {
        _ = ArgName::from(("config", '!'));
    }

    /// The display form shows the prefixed long name, and the short name if there is one
    #[test]
    fn display() {
        assert_eq!(
            ArgName::from("headless").to_string(),
            "--headless",
            "long name only"
        );
        assert_eq!(
            ArgName::from(("config", 'c')).to_string(),
            "--config/-c",
            "long and short name"
        );
    }

    /// A long key matches only the exact long name, and a short key only the exact short name
    #[test]
    fn key_matches() {
        let with_short = ArgName::from(("config", 'c'));
        let without_short = ArgName::from("headless");

        assert!(
            with_short.key_matches(KeyName::Long("config")),
            "own long name"
        );
        assert!(
            with_short.key_matches(KeyName::Short('c')),
            "own short name"
        );

        assert!(
            !with_short.key_matches(KeyName::Long("conf")),
            "prefix of long name"
        );
        assert!(
            !with_short.key_matches(KeyName::Long("configs")),
            "longer long name"
        );
        assert!(
            !with_short.key_matches(KeyName::Long("c")),
            "short name given as long key"
        );
        assert!(
            !with_short.key_matches(KeyName::Short('C')),
            "short names are case sensitive"
        );

        assert!(
            !without_short.key_matches(KeyName::Short('h')),
            "no short name, so no short key matches"
        );
    }
}
