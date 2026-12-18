pub fn bytes(v: u64, unit: usize) -> String {
    let i = if unit == 0 {
        if v >= 1000000000 {
            3
        } else if v >= 1000000 {
            2
        } else if v >= 1000 {
            1
        } else {
            0
        }
    } else {
        unit - 1
    };
    if i == 0 {
        return format!("{v} B");
    }
    let n = v as f64 / 1000f64.powi(i as i32);
    format!(
        "{} {}",
        if n > 0.0 && n < 0.001 {
            "<0.001".into()
        } else {
            format!("{n:.3}")
        },
        ["B", "KB", "MB", "GB"][i]
    )
}
