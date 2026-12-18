use super::process;
use crate::models::*;
use std::collections::{BTreeMap, HashMap};
type Counters = HashMap<(u32, String, String), (u64, u64)>;
#[derive(Default)]
pub struct Pending {
    pub seconds: BTreeMap<i64, Counters>,
    pub lost: u64,
}
impl Pending {
    pub fn record(&mut self, t: i64, pid: u32, app: String, path: String, n: u64) {
        if self.seconds.len() >= 8 && !self.seconds.contains_key(&t) {
            self.lost += 1;
            return;
        }
        let rows = self.seconds.entry(t).or_default();
        let key = (pid, app, path);
        if rows.len() >= 8192 && !rows.contains_key(&key) {
            self.lost += 1;
            return;
        }
        let row = rows.entry(key).or_default();
        row.0 += n;
        row.1 += 1;
    }
    pub fn take(&mut self, t: i64) -> Sample {
        let mut sample = Sample {
            t,
            lost: std::mem::take(&mut self.lost),
            ..Default::default()
        };
        while self
            .seconds
            .first_key_value()
            .is_some_and(|(&time, _)| time <= t)
        {
            let (time, rows) = self.seconds.pop_first().unwrap();
            sample.partial |= time != t;
            for ((pid, app, path), (bytes, count)) in rows {
                sample.writes.push(Write {
                    pid,
                    app: if app.is_empty() {
                        process::UNKNOWN.into()
                    } else {
                        app
                    },
                    path,
                    bytes,
                    count,
                })
            }
        }
        sample.partial |= sample.lost > 0;
        sample
    }
}
