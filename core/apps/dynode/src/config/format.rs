use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use serde::Deserialize;
use serde::de::{self, Deserializer};

const HEX: &[u8] = b"0123456789abcdefABCDEF";
const BASE58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
const BECH32: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7lQPZRY9X8GF2TVDW0S3JN54KHCE6MUA7L";

static NONE: Formats = Formats(BTreeMap::new());

pub fn format_name(pattern: &str) -> Option<&str> {
    pattern.strip_prefix('{')?.strip_suffix('}')
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(transparent)]
pub struct Formats(BTreeMap<String, Format>);

impl Formats {
    pub fn none() -> &'static Formats {
        &NONE
    }

    pub fn matches(&self, name: &str, value: &str) -> bool {
        self.0.get(name).is_some_and(|format| format.matches(value))
    }

    pub fn inherit(&mut self, base: &Formats) {
        for (name, format) in &base.0 {
            self.0.entry(name.clone()).or_insert_with(|| format.clone());
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(transparent)]
struct Format(#[serde(deserialize_with = "one_or_many")] Vec<Variant>);

impl Format {
    fn matches(&self, value: &str) -> bool {
        self.0.iter().any(|variant| variant.matches(value))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Variant {
    #[serde(default, deserialize_with = "one_or_many")]
    prefix: Vec<String>,
    chars: Option<Chars>,
    length: Option<Length>,
}

impl Variant {
    fn matches(&self, value: &str) -> bool {
        let length = self.length.as_ref().is_none_or(|length| length.0.contains(&value.len()));
        length && self.unprefixed(value).is_some_and(|rest| self.chars.is_none_or(|chars| chars.allows(rest)))
    }

    fn unprefixed<'a>(&self, value: &'a str) -> Option<&'a str> {
        if self.prefix.is_empty() {
            return Some(value);
        }
        self.prefix.iter().find_map(|prefix| value.strip_prefix(prefix.as_str()))
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Chars {
    Hex,
    Base58,
    Bech32,
}

impl Chars {
    fn allows(self, text: &str) -> bool {
        let alphabet = match self {
            Self::Hex => HEX,
            Self::Base58 => BASE58,
            Self::Bech32 => BECH32,
        };
        text.bytes().all(|byte| alphabet.contains(&byte))
    }
}

#[derive(Debug, Clone)]
struct Length(RangeInclusive<usize>);

impl<'de> Deserialize<'de> for Length {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum LengthConfig {
            Exact(usize),
            Range(String),
        }

        match LengthConfig::deserialize(deserializer)? {
            LengthConfig::Exact(length) => Ok(Self(length..=length)),
            LengthConfig::Range(range) => match range.split_once('-').map(|(min, max)| (min.parse(), max.parse())) {
                Some((Ok(min), Ok(max))) if min <= max => Ok(Self(min..=max)),
                _ => Err(de::Error::custom(format!("invalid length {range}"))),
            },
        }
    }
}

fn one_or_many<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Vec<T>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany<T> {
        One(T),
        Many(Vec<T>),
    }

    Ok(match OneOrMany::deserialize(deserializer)? {
        OneOrMany::One(value) => vec![value],
        OneOrMany::Many(values) => values,
    })
}

#[cfg(test)]
mod tests {
    use config::{Config, ConfigError, File, FileFormat};

    use super::*;

    const HASH: &str = "0x98dd4d9a586620f84e8066f1b015d663f9c0c94c4e0e02377840c3e6d43e2ad3";

    fn parse(yaml: &str) -> Result<Formats, ConfigError> {
        Config::builder().add_source(File::from_str(yaml, FileFormat::Yaml)).build().unwrap().try_deserialize()
    }

    fn formats(yaml: &str) -> Formats {
        parse(yaml).unwrap()
    }

    #[test]
    fn test_hex_with_prefix_and_exact_length() {
        let formats = formats("transaction_id:\n  prefix: \"0x\"\n  chars: hex\n  length: 66\n");

        assert!(formats.matches("transaction_id", HASH));
        assert!(formats.matches("transaction_id", &format!("0x{}", HASH[2..].to_uppercase())));
        for value in [&HASH[2..], &HASH[..65], &format!("{HASH}0"), "0x", "", "mvp-fantom-4E84D2BC-2ADF-4AAA-8DDD-69B959EF9551", &HASH.replace('d', "g")] {
            assert!(!formats.matches("transaction_id", value), "{value}");
        }
        assert!(!formats.matches("address", HASH));
    }

    #[test]
    fn test_length_range_and_any_length() {
        let formats = formats("number:\n  prefix: \"0x\"\n  chars: hex\n  length: 3-66\ndata:\n  prefix: \"0x\"\n  chars: hex\n");

        assert!(formats.matches("number", "0x0"));
        assert!(!formats.matches("number", "0x"));
        assert!(!formats.matches("number", &format!("0x{}", "f".repeat(65))));
        assert!(formats.matches("data", "0x"));
        assert!(!formats.matches("data", "0xsigned"));
    }

    #[test]
    fn test_prefix_list_and_chars() {
        let formats = formats("address:\n  - prefix: bc1\n    chars: bech32\n    length: 42-62\n  - prefix: [\"1\", \"3\"]\n    chars: base58\n    length: 26-35\n");

        for address in [
            "bc1qlcckhvfdazwy6azntpvyv6ruhlmkqqh3wqrzea",
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
            "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy",
            "bc1QLCCKHVFDAZWY6AZNTPVYV6RUHLMKQQH3WQRZEA",
        ] {
            assert!(formats.matches("address", address), "{address}");
        }
        for address in ["bc1qlcckhvfdazwy6azntpvyv6ruhlmkqqh3wqrzeb", "2A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfN0", ""] {
            assert!(!formats.matches("address", address), "{address}");
        }
    }

    #[test]
    fn test_inherit_keeps_own_formats() {
        let mut doge = formats("address:\n  prefix: D\n  chars: base58\n  length: 26-35\n");
        doge.inherit(&formats("address:\n  prefix: \"1\"\n  chars: base58\n  length: 26-35\ntransaction_id:\n  chars: hex\n  length: 64\n"));

        assert!(doge.matches("address", "DH5yaieqoZN36fDVciNyRueRGvGLR3mr7L"));
        assert!(!doge.matches("address", "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"));
        assert!(doge.matches("transaction_id", &HASH[2..]));
        assert!(!Formats::none().matches("transaction_id", HASH));
    }

    #[test]
    fn test_rejects_invalid_formats() {
        for yaml in ["number:\n  lenght: 64\n", "number:\n  chars: base64\n", "number:\n  length: 64-1\n", "number:\n  length: abc\n"] {
            assert!(parse(yaml).is_err(), "{yaml}");
        }
    }
}
