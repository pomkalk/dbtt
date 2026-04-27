use std::{
    env, fs,
    path::{Path, PathBuf},
};

use crossterm::event::{KeyCode, KeyEvent};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePickerState {
    pub current_dir: PathBuf,
    pub entries: Vec<FilePickerEntry>,
    pub selected: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePickerEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilePickerAction {
    None,
    Cancel,
    Selected(PathBuf),
}

impl FilePickerState {
    pub fn new(path: impl AsRef<Path>) -> Self {
        let mut picker = Self {
            current_dir: initial_dir(path.as_ref()),
            entries: Vec::new(),
            selected: 0,
            error: None,
        };
        picker.refresh();
        picker
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> FilePickerAction {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => FilePickerAction::Cancel,
            KeyCode::Char('j') | KeyCode::Down => {
                self.select_next();
                FilePickerAction::None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.select_previous();
                FilePickerAction::None
            }
            KeyCode::Char('h') | KeyCode::Left => {
                self.open_parent();
                FilePickerAction::None
            }
            KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter => self.open_selected(),
            _ => FilePickerAction::None,
        }
    }

    fn refresh(&mut self) {
        self.error = None;
        let read_dir = match fs::read_dir(&self.current_dir) {
            Ok(read_dir) => read_dir,
            Err(error) => {
                self.entries.clear();
                self.selected = 0;
                self.error = Some(format!("failed to read directory: {error}"));
                return;
            }
        };

        let mut entries = read_dir
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let path = entry.path();
                let metadata = entry.metadata().ok()?;
                let name = entry.file_name().to_string_lossy().to_string();
                Some(FilePickerEntry {
                    path,
                    name,
                    is_dir: metadata.is_dir(),
                })
            })
            .collect::<Vec<_>>();

        entries.sort_by(|left, right| {
            right
                .is_dir
                .cmp(&left.is_dir)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });

        self.entries = entries;
        if self.entries.is_empty() {
            self.selected = 0;
        } else {
            self.selected = self.selected.min(self.entries.len() - 1);
        }
    }

    fn select_next(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        self.selected = (self.selected + 1) % self.entries.len();
    }

    fn select_previous(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        self.selected = if self.selected == 0 {
            self.entries.len() - 1
        } else {
            self.selected - 1
        };
    }

    fn open_parent(&mut self) {
        if let Some(parent) = self.current_dir.parent() {
            self.current_dir = parent.to_path_buf();
            self.selected = 0;
            self.refresh();
        }
    }

    fn open_selected(&mut self) -> FilePickerAction {
        let Some(entry) = self.entries.get(self.selected) else {
            return FilePickerAction::None;
        };

        if entry.is_dir {
            self.current_dir = entry.path.clone();
            self.selected = 0;
            self.refresh();
            FilePickerAction::None
        } else {
            FilePickerAction::Selected(entry.path.clone())
        }
    }
}

fn initial_dir(path: &Path) -> PathBuf {
    if path.is_dir() {
        return path.to_path_buf();
    }

    if path.is_file() {
        return path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(default_start_dir);
    }

    default_start_dir()
}

fn default_start_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("/"))
}
