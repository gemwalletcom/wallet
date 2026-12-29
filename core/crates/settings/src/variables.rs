use config::ConfigError;

pub fn expand_variables(text: &str, mut get: impl FnMut(&str) -> Option<String>) -> Result<String, ConfigError> {
    let Some((prefix, rest)) = text.split_once("${") else {
        return Ok(text.to_string());
    };
    let (name, rest) = rest.split_once('}').ok_or_else(|| ConfigError::Message("unterminated variable".into()))?;
    let value = get(name).ok_or_else(|| ConfigError::Message(format!("missing variable: {name}")))?;
    Ok(format!("{prefix}{value}{}", expand_variables(rest, get)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expand_variables() {
        assert_eq!(expand_variables("Bearer ${TOKEN}", |_| Some("secret${LITERAL}".to_string())).unwrap(), "Bearer secret${LITERAL}");
        assert_eq!(expand_variables("${FIRST}/${SECOND}", |name| Some(name.to_lowercase())).unwrap(), "first/second");
        assert_eq!(expand_variables("${MISSING}", |_| None).unwrap_err().to_string(), "missing variable: MISSING");
        assert_eq!(expand_variables("${MISSING", |_| None).unwrap_err().to_string(), "unterminated variable");
    }
}
