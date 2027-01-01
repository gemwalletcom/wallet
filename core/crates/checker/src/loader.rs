use std::collections::{BTreeMap, HashSet};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs, io, iter, mem};

use config::{Config, ConfigError, File};
use gem_tracing::human_duration;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use serde_serializers::duration;

use crate::check::{Check, Retry, Urgency};
use crate::step::{SIGNATURE, Step};
use crate::variables::{Variables, expand, expand_text};

type Fields = Map<String, Value>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupConfig {
    group: String,
    #[serde(default)]
    defaults: Fields,
    checks: Vec<Fields>,
}

#[derive(Deserialize)]
struct CheckConfig {
    name: String,
    #[serde(default = "default_enabled")]
    enabled: bool,
    urgency: Urgency,
    #[serde(deserialize_with = "duration::deserialize")]
    interval: Duration,
    #[serde(default, deserialize_with = "duration::deserialize_option")]
    recheck: Option<Duration>,
    retry: Retry,
    #[serde(default)]
    labels: BTreeMap<String, String>,
    #[serde(default)]
    each: Vec<Variables>,
    #[serde(default)]
    steps: Vec<Fields>,
    #[serde(flatten)]
    request: Fields,
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug)]
pub struct CheckerConfig {
    pub(crate) concurrency: usize,
    pub(crate) log: LogConfig,
    pub(crate) history: HistoryConfig,
    pub checks: Vec<Check>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LogConfig {
    pub(crate) length: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HistoryConfig {
    pub(crate) path: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    concurrency: NonZeroUsize,
    log: LogConfig,
    history: HistoryConfig,
    #[serde(default)]
    defaults: Fields,
}

pub fn load_config() -> Result<CheckerConfig, ConfigError> {
    let path = env::var_os("CHECKER_CONFIG").ok_or_else(|| ConfigError::Message("CHECKER_CONFIG is not set".into()))?;
    load_file(Path::new(&path), |name| env::var(name).ok())
}

fn load_file(path: &Path, env: impl Fn(&str) -> Option<String>) -> Result<CheckerConfig, ConfigError> {
    let config: FileConfig = read(path)?;
    let mut checks = Vec::new();
    for file in check_files(&path.with_file_name("checks"))? {
        let group: GroupConfig = read(&file)?;
        checks.extend(group_checks(group, &config.defaults, &env)?);
    }
    let mut names = HashSet::new();
    match checks.iter().find(|check| !names.insert((&check.group, &check.name))) {
        Some(check) => Err(ConfigError::Message(format!("{}: two checks are named {}", check.group, check.name))),
        None => Ok(CheckerConfig {
            concurrency: config.concurrency.get(),
            log: config.log,
            history: config.history,
            checks,
        }),
    }
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<T, ConfigError> {
    Config::builder().add_source(File::from(path)).build()?.try_deserialize()
}

fn check_files(directory: &Path) -> Result<Vec<PathBuf>, ConfigError> {
    let mut files = fs::read_dir(directory)
        .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect::<io::Result<Vec<_>>>())
        .map_err(|error| ConfigError::Message(format!("cannot read {}: {error}", directory.display())))?;
    files.retain(|file| file.extension().is_some_and(|extension| extension == "yml"));
    files.sort();
    Ok(files)
}

fn group_checks(config: GroupConfig, base: &Fields, env: &impl Fn(&str) -> Option<String>) -> Result<Vec<Check>, ConfigError> {
    let GroupConfig { group, defaults, checks } = config;
    let defaults = merge(base.clone(), defaults);
    let mut result = Vec::new();
    for fields in checks {
        let mut check: CheckConfig = parse(merge(defaults.clone(), fields), &group)?;
        if !check.enabled {
            continue;
        }
        let variants = if check.each.is_empty() { vec![Variables::new()] } else { mem::take(&mut check.each) };
        for variables in variants {
            let get = |name: &str| variables.get(name).cloned().or_else(|| env(name).map(Value::String));
            let name = expand_text(&check.name, &get)?;
            let label = format!("{group}, {name}");
            let shown = steps(&check, &label, &|name| variables.get(name).cloned().or_else(|| Some(placeholder(name))))?;
            result.push(Check {
                steps: steps(&check, &label, &get)?,
                details: iter::once(format!("Every {}", human_duration(check.interval))).chain(shown.iter().map(Step::to_string)).collect::<Vec<_>>().join("\n\n"),
                group: group.clone(),
                name,
                urgency: check.urgency,
                labels: check.labels.iter().map(|(label, value)| Ok((label.clone(), expand_text(value, &get)?))).collect::<Result<_, ConfigError>>()?,
                interval: check.interval,
                recheck: check.recheck.unwrap_or(check.interval),
                retry: check.retry,
            });
        }
    }
    Ok(result)
}

fn steps(check: &CheckConfig, label: &str, get: &dyn Fn(&str) -> Option<Value>) -> Result<Vec<Step>, ConfigError> {
    let requests = if check.steps.is_empty() {
        vec![check.request.clone()]
    } else {
        check.steps.iter().map(|step| merge(check.request.clone(), step.clone())).collect()
    };
    let mut saved = HashSet::new();
    let mut recorded = HashSet::new();
    let mut steps = Vec::new();
    for request in requests {
        let is_signed = request.get("sign").is_some_and(|sign| sign.get("auth").is_some());
        let is_known = |name: &str| saved.contains(name) || (is_signed && name == SIGNATURE);
        let mut request = expand(Value::Object(request), &|name| get(name).or_else(|| is_known(name).then(|| placeholder(name)))).map_err(|error| ConfigError::Message(format!("{label}: {error}")))?;
        request.sort_all_objects();
        let step: Step = parse(request, label)?;
        if let Some(name) = step.record.keys().find(|name| !recorded.insert((*name).clone())) {
            return Err(ConfigError::Message(format!("{label}: two values are named {name}")));
        }
        saved.extend(step.save.keys().cloned());
        steps.push(step);
    }
    Ok(steps)
}

fn placeholder(name: &str) -> Value {
    Value::String(format!("${{{name}}}"))
}

fn parse<T: DeserializeOwned>(value: impl Into<Value>, label: &str) -> Result<T, ConfigError> {
    serde_json::from_value(value.into()).map_err(|error| ConfigError::Message(format!("{label}: {error}")))
}

fn merge(mut base: Fields, overrides: Fields) -> Fields {
    for (key, value) in overrides {
        let value = match (base.remove(&key), value) {
            (Some(Value::Object(base)), Value::Object(value)) => Value::Object(merge(base, value)),
            (_, value) => value,
        };
        base.insert(key, value);
    }
    base
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::keys::CheckerKeys;

    #[test]
    fn test_load_file() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/config.yml");
        let config = load_file(&path, |name| (name == "API_TOKEN").then(|| "secret".to_string())).unwrap();
        let checks = config
            .checks
            .iter()
            .map(|check| (check.group.as_str(), check.name.as_str(), check.urgency, check.interval.as_secs(), check.recheck.as_secs(), check.steps.len()))
            .collect::<Vec<_>>();

        assert_eq!((config.concurrency, config.log.length), (8, 100));
        assert_eq!(
            checks,
            [
                ("Example", "Ethereum block", Urgency::High, 300, 60, 1),
                ("Example", "Base block", Urgency::High, 300, 60, 1),
                ("Example", "Order", Urgency::Critical, 3600, 600, 3),
                ("Example", "Prices", Urgency::Low, 300, 60, 1),
            ]
        );

        assert_eq!(config.checks[1].labels, BTreeMap::from([("chain".to_string(), "base".to_string())]));
        assert_eq!(config.checks[2].labels, BTreeMap::new());

        let request = config.checks[1].steps[0].request(&Variables::new(), &CheckerKeys::mock()).unwrap();
        assert_eq!(request.url().as_str(), "https://example.com/base");
        assert_eq!(request.headers()["content-type"], "application/json");

        let saved = Variables::from([("id".to_string(), json!("q1")), ("quote".to_string(), json!({ "amount": 5 }))]);
        let request = config.checks[2].steps[2].request(&saved, &CheckerKeys::mock()).unwrap();
        assert_eq!(request.url().as_str(), "https://example.com/quotes/q1/accept");
        assert_eq!(request.headers()["authorization"], "Bearer secret");

        assert_eq!(
            config.checks[2].details,
            [
                "Every 1h",
                "Status: GET https://example.com/status\nExpects /status \"open\", latency at most 5s\nAccepts closed with status [503], /message text with \"closed\"",
                "Quote: GET https://example.com/quotes?amount=100\nExpects /errors [], /quotes a value, /quotes/0/fee at most 5, latency at most 5s",
                "Accept: POST https://example.com/quotes/${id}/accept\n{\n  \"quote\": \"${quote}\",\n  \"signature\": \"${signature}\"\n}\nExpects status [200, 201], latency at most 5s",
            ]
            .join("\n\n")
        );

        assert_eq!(load_file(&path, |_| None).unwrap_err().to_string(), "Example, Order: missing variable: API_TOKEN");
    }

    #[test]
    fn test_group_checks_rejects_mistakes() {
        for (fields, error) in [
            (
                json!({ "timout": "5s" }),
                "Example, Order: unknown field `timout`, expected one of `name`, `method`, `url`, `headers`, `body`, `sign`, `timeout`, `expect`, `accept`, `save`, `record`",
            ),
            (json!({ "expect": { "body": { "/fee": { "maximum": 5 } } } }), "Example, Order: unknown field `maximum`, expected `min` or `max`"),
            (
                json!({ "record": { "rate": { "path": "/rate" } }, "steps": [{ "name": "Quote" }, { "name": "Accept" }] }),
                "Example, Order: two values are named rate",
            ),
            (json!({ "headers": { "X-Quote": "${quote}" } }), "Example, Order: missing variable: quote"),
            (json!({ "sign": {}, "body": "${signature}" }), "Example, Order: missing variable: signature"),
        ] {
            let check = json!({ "name": "Order", "urgency": "high", "interval": "1m", "retry": { "attempts": 1, "delay": "1s" }, "url": "https://example.com" });
            let config = GroupConfig {
                group: "Example".to_string(),
                defaults: check.as_object().unwrap().clone(),
                checks: vec![fields.as_object().unwrap().clone()],
            };

            assert_eq!(group_checks(config, &Fields::new(), &|_: &str| None).unwrap_err().to_string(), error);
        }
    }
}
