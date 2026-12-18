//! Deterministic display-only data. No Sample is sent to the storage pipeline.
use crate::models::*;
pub fn report(q: &Query) -> Report {
    let mut report = Report::default();
    let apps = [
        ("msedge.exe", r"C:\Users\Alex\Cache", "data", 35),
        ("Code.exe", r"D:\Projects\Editor", "index", 24),
        ("OneDrive.exe", r"C:\Users\Alex\OneDrive", "Sync", 16),
        ("steam.exe", r"D:\Games\Downloads", "chunk", 12),
        ("System", r"C:\Windows\Logs", "System", 7),
        ("SearchIndexer.exe", r"C:\ProgramData\Search", "Search", 5),
    ];
    for (i, t) in (q.start..q.end).step_by(q.width as usize).enumerate() {
        if i == 14 {
            continue;
        }
        let mut s = Sample {
            t,
            ..Default::default()
        };
        for (j, (name, folder, file, weight)) in apps.iter().enumerate() {
            let spike = if (i + 3 * j) % 17 == 5 { 6 } else { 1 };
            for k in 1..=3 {
                let n = weight
                    * (12 + ((i * 19 + j * 13 + i * i) % 41) as u64)
                    * spike
                    * 230
                    * q.width as u64
                    / k;
                s.writes.push(Write {
                    app: name.to_string(),
                    path: format!(r"{folder}\{file}-{k}.bin"),
                    bytes: n,
                    count: 8 / k,
                    ..Default::default()
                })
            }
        }
        report.observe(q, &s);
        let b = report.buckets.get_mut(&t).unwrap();
        b.samples = (q.end - t).min(q.width) as u64;
        b.good = b.samples;
    }
    report
}
