//! Editors that "Open in …" can launch: found on this computer, chosen in
//! Settings, and remembered in the settings file.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorChoice {
    /// Whatever Windows opens `.md` files with.
    System,
    VsCode,
    NotepadPlusPlus,
    Sublime,
    Notepad,
    /// An executable the user picked.
    Custom(PathBuf),
}

impl EditorChoice {
    /// Key stored in the settings file.
    pub fn key(&self) -> String {
        match self {
            EditorChoice::System => "system".into(),
            EditorChoice::VsCode => "vscode".into(),
            EditorChoice::NotepadPlusPlus => "notepad++".into(),
            EditorChoice::Sublime => "sublime".into(),
            EditorChoice::Notepad => "notepad".into(),
            EditorChoice::Custom(path) => format!("custom:{}", path.display()),
        }
    }

    pub fn from_key(key: &str) -> Option<EditorChoice> {
        Some(match key {
            "system" => EditorChoice::System,
            "vscode" => EditorChoice::VsCode,
            "notepad++" => EditorChoice::NotepadPlusPlus,
            "sublime" => EditorChoice::Sublime,
            "notepad" => EditorChoice::Notepad,
            other => EditorChoice::Custom(PathBuf::from(other.strip_prefix("custom:")?)),
        })
    }

    pub fn label(&self) -> String {
        match self {
            EditorChoice::System => "System default".into(),
            EditorChoice::VsCode => "Visual Studio Code".into(),
            EditorChoice::NotepadPlusPlus => "Notepad++".into(),
            EditorChoice::Sublime => "Sublime Text".into(),
            EditorChoice::Notepad => "Notepad".into(),
            EditorChoice::Custom(path) => {
                path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Custom".into())
            }
        }
    }

    /// Short name for the "Open in …" button.
    pub fn button_label(&self) -> String {
        match self {
            EditorChoice::System => "Open".into(),
            EditorChoice::VsCode => "Open in VS Code".into(),
            other => format!("Open in {}", other.label()),
        }
    }

    /// The program to run; `None` for the system default.
    pub fn executable(&self) -> Option<PathBuf> {
        match self {
            EditorChoice::System => None,
            EditorChoice::Custom(path) => path.is_file().then(|| path.clone()),
            known => candidates(known).into_iter().find(|p| p.is_file()),
        }
    }

    pub fn is_installed(&self) -> bool {
        matches!(self, EditorChoice::System) || self.executable().is_some()
    }
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

/// Where each known editor is usually installed.
fn candidates(choice: &EditorChoice) -> Vec<PathBuf> {
    let local = env_path("LOCALAPPDATA");
    let pf = env_path("ProgramFiles");
    let pf86 = env_path("ProgramFiles(x86)");
    let join = |base: &Option<PathBuf>, rest: &str| base.as_ref().map(|b| b.join(rest));
    let list = match choice {
        EditorChoice::VsCode => {
            vec![join(&local, r"Programs\Microsoft VS Code\Code.exe"), join(&pf, r"Microsoft VS Code\Code.exe")]
        }
        EditorChoice::NotepadPlusPlus => {
            vec![join(&pf, r"Notepad++\notepad++.exe"), join(&pf86, r"Notepad++\notepad++.exe")]
        }
        EditorChoice::Sublime => {
            vec![join(&pf, r"Sublime Text\sublime_text.exe"), join(&pf, r"Sublime Text 3\sublime_text.exe")]
        }
        EditorChoice::Notepad => vec![join(&env_path("SystemRoot"), r"System32\notepad.exe")],
        EditorChoice::System | EditorChoice::Custom(_) => Vec::new(),
    };
    list.into_iter().flatten().collect()
}

/// The choices to offer: the system default, the editors found here, and
/// the saved custom editor if any.
pub fn available(saved: Option<&EditorChoice>) -> Vec<EditorChoice> {
    let mut list: Vec<EditorChoice> = [
        EditorChoice::System,
        EditorChoice::VsCode,
        EditorChoice::NotepadPlusPlus,
        EditorChoice::Sublime,
        EditorChoice::Notepad,
    ]
    .into_iter()
    .filter(EditorChoice::is_installed)
    .collect();
    if let Some(custom @ EditorChoice::Custom(_)) = saved {
        list.push(custom.clone());
    }
    list
}

/// The saved editor if it still exists, else VS Code when installed, else the system default.
pub fn resolve(saved: Option<&str>) -> EditorChoice {
    match saved.and_then(EditorChoice::from_key) {
        Some(choice) if choice.is_installed() => choice,
        _ if EditorChoice::VsCode.is_installed() => EditorChoice::VsCode,
        _ => EditorChoice::System,
    }
}

/// Starts `program` on `file`. The system default is opened by the caller
/// (GPUI's `open_with_system`).
pub fn launch(program: &Path, file: &Path) -> std::io::Result<()> {
    std::process::Command::new(program).arg(file).spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip() {
        for choice in [
            EditorChoice::System,
            EditorChoice::VsCode,
            EditorChoice::NotepadPlusPlus,
            EditorChoice::Sublime,
            EditorChoice::Notepad,
            EditorChoice::Custom(PathBuf::from(r"C:\Tools\typora.exe")),
        ] {
            assert_eq!(EditorChoice::from_key(&choice.key()), Some(choice));
        }
        assert_eq!(EditorChoice::from_key("unknown"), None);
    }

    #[test]
    fn labels() {
        assert_eq!(EditorChoice::Custom(PathBuf::from(r"C:\Tools\Typora.exe")).label(), "Typora");
        assert_eq!(EditorChoice::VsCode.button_label(), "Open in VS Code");
        assert_eq!(EditorChoice::System.button_label(), "Open");
    }

    #[test]
    fn missing_saved_editor_falls_back() {
        let resolved = resolve(Some(r"custom:C:\does\not\exist.exe"));
        assert!(resolved == EditorChoice::VsCode || resolved == EditorChoice::System);
        assert!(available(None).contains(&EditorChoice::System));
    }
}
