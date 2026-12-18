use serde::{Deserialize, Serialize};
use std::path::PathBuf;
pub fn directory() -> PathBuf {
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("Missing LocalAppData"));
    let renamed = local.join("WriteWatchRust");
    let legacy = local.join("DiskScopeRust");
    if renamed.exists() || !legacy.exists() {
        renamed
    } else {
        legacy
    }
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: usize,
    pub disable_animations: bool,
    pub unit: usize,
    pub refresh: u64,
    pub limit: usize,
    pub excluded: String,
    pub folders: String,
    pub auto: bool,
    pub startup: bool,
    pub persistent_approval: bool,
    pub hidden: bool,
    pub minimize: bool,
    pub close: bool,
    pub days: i64,
    pub write_mb: u64,
    pub usage: u64,
    pub alerts: bool,
    pub cooldown: u64,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            theme: 0,
            disable_animations: false,
            unit: 0,
            refresh: 1,
            limit: 10,
            excluded: String::new(),
            folders: String::new(),
            auto: false,
            startup: false,
            persistent_approval: false,
            hidden: false,
            minimize: false,
            close: false,
            days: 30,
            write_mb: 512,
            usage: 90,
            alerts: false,
            cooldown: 10,
        }
    }
}
impl Config {
    pub fn excludes(&self, app: &str, path: &str) -> bool {
        self.excluded
            .split(',')
            .any(|s| !s.trim().is_empty() && s.trim().eq_ignore_ascii_case(app))
            || self
                .folders
                .split(';')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .any(|s| {
                    path.to_lowercase()
                        .starts_with(&(s.trim_end_matches('\\').to_lowercase() + "\\"))
                })
    }
    pub fn save(&self) -> crate::error::Result<()> {
        let file = directory().join("settings.json");
        let tmp = file.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, file)?;
        Ok(())
    }
}
