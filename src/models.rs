use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
#[derive(Default, Serialize, Deserialize, Clone, Debug)]
pub struct Write {
    pub pid: u32,
    pub app: String,
    pub path: String,
    pub bytes: u64,
    pub count: u64,
}
#[derive(Default, Serialize, Deserialize, Clone, Debug)]
pub struct Sample {
    pub t: i64,
    pub lost: u64,
    pub partial: bool,
    pub writes: Vec<Write>,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Query {
    pub start: i64,
    pub end: i64,
    pub width: i64,
    pub drives: Vec<String>,
    pub search: String,
    pub selected: Option<i64>,
    pub preview: bool,
}
impl Query {
    pub fn accepts(&self, app: &str, path: &str) -> bool {
        (self.drives.is_empty()
            || self
                .drives
                .iter()
                .any(|v| v == crate::monitor::volumes::drive(path)))
            && (self.search.is_empty()
                || app.to_lowercase().contains(&self.search.to_lowercase())
                || path.to_lowercase().contains(&self.search.to_lowercase()))
    }
    pub fn bucket(&self, t: i64) -> i64 {
        self.start + (t - self.start).div_euclid(self.width) * self.width
    }
}
#[derive(Default)]
pub struct Bucket {
    pub total: u64,
    pub writers: HashMap<String, u64>,
    pub good: u64,
    pub samples: u64,
    pub lost: u64,
}
impl Bucket {
    pub fn leader(&self) -> (&str, u64) {
        self.writers
            .iter()
            .max_by_key(|(name, n)| (*n, *name))
            .map(|(a, b)| (a.as_str(), *b))
            .unwrap_or(("None", 0))
    }
}
#[derive(Default)]
pub struct Writer {
    pub bytes: u64,
    pub files: HashMap<String, (u64, u64)>,
}
#[derive(Default)]
pub struct Report {
    pub buckets: BTreeMap<i64, Bucket>,
    pub writers: HashMap<String, Writer>,
    pub daily: BTreeMap<String, u64>,
    pub total: u64,
    pub ranked_total: u64,
    pub truncated: bool,
}
impl Report {
    pub fn coverage(&self, q: &Query) -> f32 {
        (self.buckets.values().map(|b| b.good).sum::<u64>() as f32
            / (q.end - q.start).max(1) as f32)
            .min(1.)
    }
    pub fn ranking(&self) -> Vec<(&String, &Writer)> {
        let mut rows: Vec<_> = self.writers.iter().collect();
        rows.sort_by_key(|(name, w)| (std::cmp::Reverse(w.bytes), *name));
        rows
    }
}
pub fn share(n: u64, total: u64) -> f32 {
    n as f32 / total.max(1) as f32
}
