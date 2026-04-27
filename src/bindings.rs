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
        keys: "j/k",
        description: "move in focused list",
    },
    Binding {
        keys: "n/p",
        description: "next/previous data page",
    },
    Binding {
        keys: "Ctrl+u",
        description: "move half page up in data",
    },
    Binding {
        keys: "Ctrl+d",
        description: "mark row for deletion",
    },
    Binding {
        keys: "g/G",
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
        keys: "i/Enter",
        description: "inspect selected cell",
    },
    Binding {
        keys: "e",
        description: "edit selected cell",
    },
    Binding {
        keys: "A",
        description: "add new row",
    },
    Binding {
        keys: "D",
        description: "duplicate selected row",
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
        keys: "f/F",
        description: "configure/reset filter and sort",
    },
    Binding {
        keys: "*/%",
        description: "filter by selected column/cell value",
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
        keys: "v",
        description: "choose visible databases",
    },
    Binding {
        keys: "1/2/3",
        description: "switch left tab",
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
