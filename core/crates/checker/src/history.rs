use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::SystemTime;
use std::{fs, io};

use gem_tracing::human_duration;
use number_formatter::{ValueFormatter, ValueStyle};
use serde::{Deserialize, Serialize};

use crate::check::{Failure, FailureReason};
use crate::record::{Movement, Record, Values};

pub(crate) type Histories = HashMap<String, History>;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
struct Reading {
    value: f64,
    at: SystemTime,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(transparent)]
pub(crate) struct History {
    readings: HashMap<String, Reading>,
}

impl History {
    pub(crate) fn check(&mut self, records: &BTreeMap<String, Record>, values: &Values, at: SystemTime) -> Result<(), Failure> {
        for (name, value) in values {
            let Some(movement) = records.get(name).and_then(|record| record.must) else { continue };
            let reading = Reading { value: *value, at };
            let last = self.readings.entry(name.clone()).or_insert(reading);
            let (is_moved, limit, verb) = match movement {
                Movement::Increase(limit) => (reading.value > last.value, limit, "increase"),
                Movement::Change(limit) => (reading.value != last.value, limit, "change"),
            };
            if is_moved {
                *last = reading;
            }
            if at.duration_since(last.at).is_ok_and(|age| age > limit) {
                let last = ValueFormatter::format_f64(ValueStyle::Full, last.value);
                return Err(Failure::new(FailureReason::Stale, format!("{name} did not {verb} from {last} in {}", human_duration(limit))));
            }
        }
        Ok(())
    }
}

pub(crate) fn load(path: &Path) -> io::Result<Histories> {
    match fs::read(path) {
        Ok(data) => Ok(serde_json::from_slice(&data)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Histories::new()),
        Err(error) => Err(error),
    }
}

pub(crate) fn save(path: &Path, histories: &Histories) -> io::Result<()> {
    fs::write(path, serde_json::to_vec(histories)?)
}

#[cfg(test)]
impl History {
    pub(crate) fn mock(name: &str, value: f64, at: SystemTime) -> Self {
        Self {
            readings: HashMap::from([(name.to_string(), Reading { value, at })]),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use primitives::testkit::temp_dir::TempDir;
    use serde_json::{Value, json};

    use super::*;

    fn read(history: &mut History, must: Value, value: f64, seconds: u64) -> Result<(), String> {
        let records = BTreeMap::from([("block".to_string(), Record::deserialize(json!({ "path": "/result", "must": must })).unwrap())]);
        let values = Values::from([("block".to_string(), value)]);
        history.check(&records, &values, SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)).map_err(|failure| failure.message)
    }

    #[test]
    fn test_check_expects_an_increase() {
        let mut history = History::default();
        let must = json!({ "increase": "5m" });

        assert_eq!(read(&mut history, must.clone(), 10_402_506.0, 0), Ok(()));
        assert_eq!(read(&mut history, must.clone(), 10_402_505.0, 300), Ok(()));
        assert_eq!(read(&mut history, must.clone(), 10_402_505.0, 360), Err("block did not increase from 10,402,506 in 5m".to_string()));
        assert_eq!(read(&mut history, must, 10_402_507.0, 420), Ok(()));
    }

    #[test]
    fn test_check_expects_a_change() {
        let mut history = History::default();
        let must = json!({ "change": "5m" });

        assert_eq!(read(&mut history, must.clone(), 100.0, 0), Ok(()));
        assert_eq!(read(&mut history, must.clone(), 100.0, 301), Err("block did not change from 100 in 5m".to_string()));
        assert_eq!(read(&mut history, must, 99.0, 302), Ok(()));
    }

    #[test]
    fn test_save_and_load() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("history.json");
        assert_eq!(load(&path).unwrap(), Histories::new());

        let histories = Histories::from([("Example".to_string(), History::mock("block", 100.0, SystemTime::now()))]);
        save(&path, &histories).unwrap();
        assert_eq!(load(&path).unwrap(), histories);

        fs::write(&path, "{").unwrap();
        assert_eq!(load(&path).unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
    }
}
