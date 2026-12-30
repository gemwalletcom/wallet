use std::fmt;

use serde_json::Value;

const MAX_NAME_LENGTH: usize = 40;
const MAX_LITERAL_LENGTH: usize = 24;
const REDACTED: &str = ":value";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Chain,
    Method(String),
    Path,
    HttpMethod(String),
    PathFormat(String),
    Params(String, Mismatch),
    Request(Mismatch),
}

impl Refusal {
    fn rank(&self) -> usize {
        match self {
            Self::Chain | Self::Method(_) | Self::Path => 0,
            Self::HttpMethod(_) => 1,
            Self::PathFormat(_) => 2,
            Self::Params(_, mismatch) | Self::Request(mismatch) => 3 + mismatch.depth,
        }
    }

    pub(super) fn closest<T>(results: impl IntoIterator<Item = Result<T, Self>>, fallback: impl FnOnce() -> Self) -> Result<T, Self> {
        let mut closest: Option<Self> = None;
        for result in results {
            match result {
                Ok(value) => return Ok(value),
                Err(refusal) if closest.as_ref().is_none_or(|closest| refusal.rank() > closest.rank()) => closest = Some(refusal),
                Err(_) => {}
            }
        }
        Err(closest.unwrap_or_else(fallback))
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Chain => formatter.write_str("chain is not allowed"),
            Self::Method(method) => write!(formatter, "{} is not allowed", redact(method)),
            Self::Path => formatter.write_str("path is not allowed"),
            Self::HttpMethod(method) => write!(formatter, "{} is not allowed on this path", redact(method)),
            Self::PathFormat(pattern) => write!(formatter, "path is not {pattern}"),
            Self::Params(method, mismatch) => write!(formatter, "{} {mismatch}", redact(method)),
            Self::Request(mismatch) => write!(formatter, "{mismatch}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    at: String,
    depth: usize,
    expected: Expected,
}

impl fmt::Display for Mismatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.at, self.expected)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Expected {
    Format(String),
    Literal(String),
    Listed,
    Object,
    List,
    Values(usize),
    OneValue,
    Absent,
}

impl Expected {
    pub(super) fn pattern(pattern: &Value) -> Self {
        match pattern {
            Value::Object(_) => Self::Object,
            Value::Array(_) => Self::List,
            Value::String(text) if text.len() <= MAX_LITERAL_LENGTH && !text.contains(char::is_whitespace) => Self::Literal(text.clone()),
            Value::String(_) => Self::Listed,
            other => Self::Literal(other.to_string()),
        }
    }
}

impl fmt::Display for Expected {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format(name) => write!(formatter, "is not {{{name}}}"),
            Self::Literal(text) => write!(formatter, "is not {text}"),
            Self::Listed => formatter.write_str("is not an allowed value"),
            Self::Object => formatter.write_str("is not an object"),
            Self::List => formatter.write_str("is not a list"),
            Self::Values(count) => write!(formatter, "has more than {count} {}", if *count == 1 { "value" } else { "values" }),
            Self::OneValue => formatter.write_str("must have one value"),
            Self::Absent => formatter.write_str("is not allowed"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum At<'a> {
    Root(&'static str),
    Key(&'a At<'a>, &'a str),
    Index(&'a At<'a>, usize),
}

impl At<'_> {
    pub(super) fn mismatch(self, expected: Expected) -> Mismatch {
        Mismatch {
            at: self.to_string(),
            depth: self.depth(),
            expected,
        }
    }

    fn depth(self) -> usize {
        match self {
            Self::Root(_) => 0,
            Self::Key(parent, _) | Self::Index(parent, _) => parent.depth() + 1,
        }
    }
}

impl fmt::Display for At<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Root(name) => formatter.write_str(name),
            Self::Key(parent, key) => write!(formatter, "{parent}.{}", redact(key)),
            Self::Index(parent, index) => write!(formatter, "{parent}[{index}]"),
        }
    }
}

fn redact(name: &str) -> &str {
    let readable = (1..=MAX_NAME_LENGTH).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    if readable { name } else { REDACTED }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn test_names_a_field_without_its_value() {
        let params = At::Root("params");
        let call = At::Index(&params, 0);

        assert_eq!(At::Key(&call, "to").mismatch(Expected::Format("address".to_string())).to_string(), "params[0].to is not {address}");
        assert_eq!(At::Key(&call, "abandon ability able about").mismatch(Expected::Absent).to_string(), "params[0].:value is not allowed");
        assert_eq!(Refusal::Method("abandon ability able about".to_string()).to_string(), ":value is not allowed");
    }

    #[test]
    fn test_shows_short_literals_only() {
        assert_eq!(Expected::pattern(&json!("latest")).to_string(), "is not latest");
        assert_eq!(Expected::pattern(&json!(false)).to_string(), "is not false");
        assert_eq!(Expected::pattern(&json!("query GetBalance($address: String!) { balance }")).to_string(), "is not an allowed value");
        assert_eq!(Expected::pattern(&json!({"encoding": "base64"})).to_string(), "is not an object");
    }

    #[test]
    fn test_closest_keeps_the_deepest_refusal() {
        let params = At::Root("params");
        let shallow = Refusal::Params("getAccountInfo".to_string(), At::Index(&params, 0).mismatch(Expected::Format("address".to_string())));
        let first = At::Index(&params, 1);
        let deep = Refusal::Params("getAccountInfo".to_string(), At::Key(&first, "encoding").mismatch(Expected::Literal("base64".to_string())));

        assert_eq!(Refusal::closest::<()>([Err(shallow.clone()), Err(deep.clone())], || Refusal::Path), Err(deep.clone()));
        assert_eq!(Refusal::closest::<()>([Err(deep.clone()), Err(shallow)], || Refusal::Path), Err(deep));
        assert_eq!(Refusal::closest([Err(Refusal::Path), Ok(1)], || Refusal::Path), Ok(1));
        assert_eq!(Refusal::closest::<()>([], || Refusal::Path), Err(Refusal::Path));
    }
}
