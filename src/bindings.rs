use crossterm::event::{KeyCode, KeyEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    MoveDown,
    MoveUp,
    Delete,
    NewConnection,
    EditConnection,
    Connect,
    ShowInfo,
    TestConnection,
    ToggleHelp,
    Refresh,
    Confirm,
    Cancel,
    Quit,
    None,
}

#[derive(Debug, Clone, Copy)]
pub struct Binding {
    pub keys: &'static str,
    pub description: &'static str,
}

pub const CONNECTIONS_BINDINGS: &[Binding] = &[
    Binding {
        keys: "j/k",
        description: "select connection",
    },
    Binding {
        keys: "c/Enter",
        description: "connect",
    },
    Binding {
        keys: "n",
        description: "new connection",
    },
    Binding {
        keys: "e",
        description: "edit selected",
    },
    Binding {
        keys: "i",
        description: "show connection info",
    },
    Binding {
        keys: "t",
        description: "test selected connection",
    },
    Binding {
        keys: "d",
        description: "delete selected",
    },
    Binding {
        keys: "?",
        description: "help",
    },
    Binding {
        keys: "R",
        description: "refresh current view",
    },
    Binding {
        keys: "q/Q",
        description: "quit",
    },
    Binding {
        keys: "I",
        description: "notification history",
    },
];

pub const DATABASE_BINDINGS: &[Binding] = &[
    Binding {
        keys: "Esc/q",
        description: "back to connections",
    },
    Binding {
        keys: "Tab",
        description: "focus next column",
    },
    Binding {
        keys: "Shift+Tab",
        description: "focus previous column",
    },
    Binding {
        keys: "Ctrl+O",
        description: "focus database navigation",
    },
    Binding {
        keys: "h/j/k/l",
        description: "move in navigation or data table",
    },
    Binding {
        keys: "arrows",
        description: "move in navigation or data table",
    },
    Binding {
        keys: "]/[",
        description: "next/previous data page",
    },
    Binding {
        keys: "Ctrl+d/u",
        description: "move half page down/up in data",
    },
    Binding {
        keys: "Ctrl+f/b",
        description: "move full page down/up in data",
    },
    Binding {
        keys: "dd",
        description: "mark row for deletion",
    },
    Binding {
        keys: "gg/G",
        description: "move to start/end of data page",
    },
    Binding {
        keys: "M",
        description: "change data limit",
    },
    Binding {
        keys: "c",
        description: "count table rows",
    },
    Binding {
        keys: "Enter/K",
        description: "inspect selected cell or enter focused workspace",
    },
    Binding {
        keys: "e/i",
        description: "edit selected cell",
    },
    Binding {
        keys: "A/o/O",
        description: "add new row",
    },
    Binding {
        keys: "yy/p",
        description: "yank row / paste as pending insert",
    },
    Binding {
        keys: "D",
        description: "duplicate selected row in new row modal",
    },
    Binding {
        keys: "Ctrl+A",
        description: "show pending table edits",
    },
    Binding {
        keys: "Ctrl+S",
        description: "execute pending table edits",
    },
    Binding {
        keys: "u/U",
        description: "remove pending cell/row changes",
    },
    Binding {
        keys: "v/V",
        description: "configure/reset table columns",
    },
    Binding {
        keys: "f/F or /",
        description: "configure/reset filter and sort",
    },
    Binding {
        keys: "*/%",
        description: "filter by selected column/cell value",
    },
    Binding {
        keys: "Ctrl+F",
        description: "filter database navigation",
    },
    Binding {
        keys: "l/Enter",
        description: "open or select database node",
    },
    Binding {
        keys: "h",
        description: "collapse database node",
    },
    Binding {
        keys: "zo/zc/za",
        description: "open/close/toggle database node",
    },
    Binding {
        keys: "zR/zM",
        description: "expand/collapse all database nodes",
    },
    Binding {
        keys: "v",
        description: "choose visible databases",
    },
    Binding {
        keys: "1/2/3",
        description: "switch left/property tabs",
    },
    Binding {
        keys: "1/2",
        description: "switch workspace data/properties tabs",
    },
    Binding {
        keys: "Q",
        description: "quit",
    },
    Binding {
        keys: "I",
        description: "notification history",
    },
    Binding {
        keys: "?",
        description: "help",
    },
    Binding {
        keys: "R",
        description: "refresh current view",
    },
];

pub const MODAL_BINDINGS: &[Binding] = &[
    Binding {
        keys: "y/Enter",
        description: "confirm",
    },
    Binding {
        keys: "n/Esc/q",
        description: "cancel",
    },
    Binding {
        keys: "?",
        description: "help",
    },
    Binding {
        keys: "R",
        description: "refresh current view",
    },
];

pub const CONNECTION_INFO_BINDINGS: &[Binding] = &[
    Binding {
        keys: "Esc/q/Enter",
        description: "close",
    },
    Binding {
        keys: "?",
        description: "help",
    },
];

pub const NOTIFICATION_HISTORY_BINDINGS: &[Binding] = &[
    Binding {
        keys: "j/k",
        description: "select notification",
    },
    Binding {
        keys: "arrows",
        description: "select notification",
    },
    Binding {
        keys: "Enter",
        description: "open selected notification details",
    },
    Binding {
        keys: "Esc/q",
        description: "close",
    },
];

pub const DATABASE_VISIBILITY_BINDINGS: &[Binding] = &[
    Binding {
        keys: "j/k",
        description: "move",
    },
    Binding {
        keys: "arrows",
        description: "move",
    },
    Binding {
        keys: "Space",
        description: "toggle database",
    },
    Binding {
        keys: "Enter",
        description: "save",
    },
    Binding {
        keys: "Esc/q",
        description: "cancel",
    },
];

pub const TABLE_COLUMNS_BINDINGS: &[Binding] = &[
    Binding {
        keys: "j/k",
        description: "move",
    },
    Binding {
        keys: "arrows",
        description: "move",
    },
    Binding {
        keys: "J/K",
        description: "reorder selected column",
    },
    Binding {
        keys: "Space",
        description: "toggle visibility",
    },
    Binding {
        keys: "Enter",
        description: "save",
    },
    Binding {
        keys: "Esc/q",
        description: "cancel",
    },
];

pub const TABLE_QUERY_BINDINGS: &[Binding] = &[
    Binding {
        keys: "Tab",
        description: "switch field or accept completion",
    },
    Binding {
        keys: "Shift+Tab",
        description: "switch field",
    },
    Binding {
        keys: "Ctrl+N/P",
        description: "next/previous completion",
    },
    Binding {
        keys: "Enter",
        description: "newline in filter or accept completion",
    },
    Binding {
        keys: "Ctrl+S",
        description: "apply filter and sort",
    },
    Binding {
        keys: "Esc/q",
        description: "cancel",
    },
];

pub const NEW_ROW_BINDINGS: &[Binding] = &[
    Binding {
        keys: "Up/Down",
        description: "move between fields",
    },
    Binding {
        keys: "Tab",
        description: "next field",
    },
    Binding {
        keys: "Shift+Tab",
        description: "previous field",
    },
    Binding {
        keys: "Left/Right",
        description: "move cursor in value",
    },
    Binding {
        keys: "Ctrl+U",
        description: "set NULL",
    },
    Binding {
        keys: "Ctrl+N",
        description: "open field actions",
    },
    Binding {
        keys: "Ctrl+S",
        description: "queue insert",
    },
    Binding {
        keys: "Esc/q",
        description: "cancel",
    },
];

pub const CELL_EDIT_BINDINGS: &[Binding] = &[
    Binding {
        keys: "Left/Right",
        description: "move cursor",
    },
    Binding {
        keys: "Home/End",
        description: "move to value edges",
    },
    Binding {
        keys: "Backspace/Delete",
        description: "delete character",
    },
    Binding {
        keys: "Ctrl+U",
        description: "set NULL",
    },
    Binding {
        keys: "Enter",
        description: "queue edit",
    },
    Binding {
        keys: "Esc/q",
        description: "cancel",
    },
];

pub const CELL_DETAILS_BINDINGS: &[Binding] = &[
    Binding {
        keys: "h/j/k/l",
        description: "scroll value",
    },
    Binding {
        keys: "arrows",
        description: "scroll value",
    },
    Binding {
        keys: "J",
        description: "pretty-print JSON",
    },
    Binding {
        keys: "Esc/q/Enter",
        description: "close",
    },
];

pub const PENDING_TABLE_CHANGES_BINDINGS: &[Binding] = &[
    Binding {
        keys: "j/k",
        description: "select change",
    },
    Binding {
        keys: "arrows",
        description: "select change",
    },
    Binding {
        keys: "d",
        description: "remove selected change",
    },
    Binding {
        keys: "Ctrl+S",
        description: "execute all changes",
    },
    Binding {
        keys: "Esc/q",
        description: "cancel",
    },
];

pub const TABLE_LIMIT_BINDINGS: &[Binding] = &[
    Binding {
        keys: "Left/Right",
        description: "move cursor",
    },
    Binding {
        keys: "Backspace/Delete",
        description: "delete digit",
    },
    Binding {
        keys: "Enter",
        description: "apply limit",
    },
    Binding {
        keys: "Esc/q",
        description: "cancel",
    },
];

pub const FILE_PICKER_BINDINGS: &[Binding] = &[
    Binding {
        keys: "j/k",
        description: "move",
    },
    Binding {
        keys: "arrows",
        description: "move, open, or go parent",
    },
    Binding {
        keys: "Backspace",
        description: "go parent",
    },
    Binding {
        keys: "h",
        description: "toggle hidden files",
    },
    Binding {
        keys: "Ctrl+F",
        description: "filter files",
    },
    Binding {
        keys: "l/Enter",
        description: "open or select",
    },
    Binding {
        keys: "Esc/q",
        description: "cancel",
    },
];

pub const TEXT_INPUT_BINDINGS: &[Binding] = &[
    Binding {
        keys: "Left/Right",
        description: "move cursor",
    },
    Binding {
        keys: "Home/End",
        description: "move to value edges",
    },
    Binding {
        keys: "Enter",
        description: "save value",
    },
    Binding {
        keys: "Esc",
        description: "cancel",
    },
];

pub const NEW_CONNECTION_BINDINGS: &[Binding] = &[
    Binding {
        keys: "j/k",
        description: "move between fields",
    },
    Binding {
        keys: "h/l",
        description: "switch tabs",
    },
    Binding {
        keys: "Tab",
        description: "next field",
    },
    Binding {
        keys: "Shift+Tab",
        description: "previous field",
    },
    Binding {
        keys: "1/2",
        description: "switch tabs directly",
    },
    Binding {
        keys: "Enter",
        description: "edit field, open dropdown, open file picker, or activate button",
    },
    Binding {
        keys: "Space",
        description: "open dropdown or toggle SSH",
    },
    Binding {
        keys: "Ctrl+S",
        description: "save connection",
    },
    Binding {
        keys: "Ctrl+T",
        description: "test connection",
    },
    Binding {
        keys: "I",
        description: "notification history",
    },
    Binding {
        keys: "?",
        description: "help",
    },
    Binding {
        keys: "arrows",
        description: "also navigate dropdowns and file picker",
    },
    Binding {
        keys: "Esc/q",
        description: "cancel",
    },
];

pub fn action_for_key(key: KeyEvent) -> Action {
    match key.code {
        KeyCode::Char('j') | KeyCode::Down => Action::MoveDown,
        KeyCode::Char('k') | KeyCode::Up => Action::MoveUp,
        KeyCode::Char('d') => Action::Delete,
        KeyCode::Char('n') => Action::NewConnection,
        KeyCode::Char('e') => Action::EditConnection,
        KeyCode::Char('i') => Action::ShowInfo,
        KeyCode::Char('t') => Action::TestConnection,
        KeyCode::Char('c') | KeyCode::Enter => Action::Connect,
        KeyCode::Char('?') => Action::ToggleHelp,
        KeyCode::Char('R') => Action::Refresh,
        KeyCode::Char('y') => Action::Confirm,
        KeyCode::Esc => Action::Cancel,
        KeyCode::Char('q') | KeyCode::Char('Q') => Action::Quit,
        _ => Action::None,
    }
}

pub fn modal_action_for_key(key: KeyEvent) -> Action {
    match key.code {
        KeyCode::Char('y') | KeyCode::Enter => Action::Confirm,
        KeyCode::Char('n') | KeyCode::Char('q') | KeyCode::Esc => Action::Cancel,
        KeyCode::Char('?') => Action::ToggleHelp,
        KeyCode::Char('R') => Action::Refresh,
        KeyCode::Char('Q') => Action::Quit,
        _ => Action::None,
    }
}
