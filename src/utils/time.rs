use chrono::{Local, NaiveDate, TimeZone};
pub fn now() -> i64 {
    Local::now().timestamp()
}
pub fn stamp(t: i64, fmt: &str) -> String {
    Local
        .timestamp_opt(t, 0)
        .earliest()
        .map(|v| v.format(fmt).to_string())
        .unwrap_or_default()
}
pub fn midnight(d: NaiveDate) -> i64 {
    Local
        .from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap())
        .earliest()
        .map(|v| v.timestamp())
        .unwrap_or_default()
}
pub fn floor(t: i64, width: i64) -> i64 {
    t.div_euclid(width) * width
}
