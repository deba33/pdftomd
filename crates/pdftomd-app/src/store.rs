//! Small persistent state: recent files and the chosen theme, kept in
//! `%APPDATA%\PDF2MD\state.json`.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const MAX_RECENT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecentStatus {
    Opened,
    Converted,
    ConvertedWithOcr,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: PathBuf,
    /// Seconds since the Unix epoch.
    pub when: u64,
    pub status: RecentStatus,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub recent: Vec<RecentFile>,
    /// Show the log while converting (default on).
    #[serde(default)]
    pub log_visible: Option<bool>,
    /// Editor for "Open in …": see `editors::EditorChoice::key`.
    #[serde(default)]
    pub editor: Option<String>,
    /// Run OCR models on the GPU when one is available (default on).
    #[serde(default)]
    pub use_gpu: Option<bool>,
}

fn store_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").map(PathBuf::from)?;
    Some(base.join("PDF2MD").join("state.json"))
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Store {
    pub fn load() -> Self {
        store_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = store_path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    /// Records `path` at the top of the recent list. A later "opened" does
    /// not hide an earlier conversion of the same file.
    pub fn touch(&mut self, path: &Path, status: RecentStatus) {
        let previous = self.recent.iter().position(|r| r.path == path).map(|i| self.recent.remove(i));
        let status = match (status, previous.map(|p| p.status)) {
            (RecentStatus::Opened, Some(prev)) => prev,
            _ => status,
        };
        self.recent.insert(0, RecentFile { path: path.to_path_buf(), when: now(), status });
        self.recent.truncate(MAX_RECENT);
    }
}

impl Store {
    /// Recent conversions whose PDF and Markdown both still sit in the same
    /// folder, newest first.
    pub fn converted_recents(&self) -> Vec<RecentFile> {
        self.recent
            .iter()
            .filter(|r| r.status != RecentStatus::Opened && r.path.is_file() && r.path.with_extension("md").is_file())
            .cloned()
            .collect()
    }
}

/// "Today", "Yesterday" or a short date such as "Dec 19". Days are counted
/// in UTC; the label is only a hint.
pub fn relative_day(when: u64, now: u64) -> String {
    let day = when / 86_400;
    let today = now / 86_400;
    match today.saturating_sub(day) {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => {
            let (_, month, d) = civil_from_days(day as i64);
            const MONTHS: [&str; 12] =
                ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            format!("{} {}", MONTHS[(month - 1) as usize], d)
        }
    }
}

/// Converts days since 1970-01-01 to a (year, month, day) civil date.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_806), (2026, 12, 19));
    }

    #[test]
    fn relative_days() {
        let now = 20_811 * 86_400 + 3_600;
        assert_eq!(relative_day(now - 60, now), "Today");
        assert_eq!(relative_day(now - 86_400, now), "Yesterday");
        assert_eq!(relative_day(20_806 * 86_400, now), "Dec 19");
    }

    #[test]
    fn older_state_files_still_load() {
        // 0.2.0 files had a "theme" key; it is ignored now.
        let store: Store = serde_json::from_str(r#"{"recent": [], "theme": "dark"}"#).unwrap();
        assert_eq!(store.use_gpu, None);
        assert_eq!(store.editor, None);
    }

    #[test]
    fn recents_need_both_pdf_and_markdown() {
        let dir = std::env::temp_dir().join(format!("pdftomd-recents-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let both = dir.join("both.pdf");
        let pdf_only = dir.join("pdf-only.pdf");
        std::fs::write(&both, b"%PDF-").unwrap();
        std::fs::write(both.with_extension("md"), b"# x").unwrap();
        std::fs::write(&pdf_only, b"%PDF-").unwrap();

        let mut store = Store::default();
        store.touch(&pdf_only, RecentStatus::Converted);
        store.touch(&both, RecentStatus::Converted);
        store.touch(&dir.join("gone.pdf"), RecentStatus::Converted);
        let shown: Vec<_> = store.converted_recents().into_iter().map(|r| r.path).collect();
        assert_eq!(shown, vec![both]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn touch_keeps_conversion_status() {
        let mut store = Store::default();
        let p = Path::new("C:/a.pdf");
        store.touch(p, RecentStatus::Converted);
        store.touch(p, RecentStatus::Opened);
        assert_eq!(store.recent.len(), 1);
        assert_eq!(store.recent[0].status, RecentStatus::Converted);
    }
}
