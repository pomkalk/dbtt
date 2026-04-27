use crate::{connections::Connection, db::DatabaseEntity};

#[derive(Debug, Clone)]
pub struct DatabaseViewState {
    pub connection: Connection,
    pub focus: DatabaseFocus,
    pub left_tab: LeftTab,
    pub workspace_tab: WorkspaceTab,
    pub selected_entity: Option<SelectedEntity>,
    pub databases: Vec<DatabaseNode>,
    pub selected_row: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseFocus {
    Left,
    WorkspaceTabs,
    WorkspaceBody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftTab {
    Db,
    Queries,
    Export,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceTab {
    Data,
    TableProperties,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedEntity {
    pub database: String,
    pub name: String,
    pub kind: crate::db::DatabaseEntityKind,
}

#[derive(Debug, Clone)]
pub struct DatabaseNode {
    pub name: String,
    pub expanded: bool,
    pub tables_expanded: bool,
    pub views_expanded: bool,
    pub entities: Option<Vec<DatabaseEntity>>,
}

#[derive(Debug, Clone)]
pub struct DatabaseVisibilityForm {
    pub connection_id: String,
    pub databases: Vec<DatabaseVisibilityChoice>,
    pub selected: usize,
}

#[derive(Debug, Clone)]
pub struct DatabaseVisibilityChoice {
    pub name: String,
    pub checked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseRow {
    Database(usize),
    TablesGroup(usize),
    ViewsGroup(usize),
    Table(usize, usize),
    View(usize, usize),
}

impl DatabaseViewState {
    pub fn new(connection: Connection, databases: Vec<String>) -> Self {
        Self {
            connection,
            focus: DatabaseFocus::Left,
            left_tab: LeftTab::Db,
            workspace_tab: WorkspaceTab::Data,
            selected_entity: None,
            databases: databases
                .into_iter()
                .map(|name| DatabaseNode {
                    name,
                    expanded: false,
                    tables_expanded: false,
                    views_expanded: false,
                    entities: None,
                })
                .collect(),
            selected_row: 0,
        }
    }

    pub fn rows(&self) -> Vec<DatabaseRow> {
        let mut rows = Vec::new();
        for (database_index, database) in self.databases.iter().enumerate() {
            rows.push(DatabaseRow::Database(database_index));
            if !database.expanded {
                continue;
            }

            rows.push(DatabaseRow::TablesGroup(database_index));
            if let Some(entities) = &database.entities {
                if database.tables_expanded {
                    rows.extend(
                        entities
                            .iter()
                            .enumerate()
                            .filter(|(_, entity)| {
                                entity.kind == crate::db::DatabaseEntityKind::Table
                            })
                            .map(|(entity_index, _)| {
                                DatabaseRow::Table(database_index, entity_index)
                            }),
                    );
                }

                rows.push(DatabaseRow::ViewsGroup(database_index));
                if database.views_expanded {
                    rows.extend(
                        entities
                            .iter()
                            .enumerate()
                            .filter(|(_, entity)| {
                                entity.kind == crate::db::DatabaseEntityKind::View
                            })
                            .map(|(entity_index, _)| {
                                DatabaseRow::View(database_index, entity_index)
                            }),
                    );
                }
            } else {
                rows.push(DatabaseRow::ViewsGroup(database_index));
            }
        }
        rows
    }

    pub fn select_next(&mut self) {
        let row_count = self.rows().len();
        if row_count > 0 {
            self.selected_row = (self.selected_row + 1) % row_count;
        }
    }

    pub fn select_previous(&mut self) {
        let row_count = self.rows().len();
        if row_count == 0 {
            return;
        }
        self.selected_row = if self.selected_row == 0 {
            row_count - 1
        } else {
            self.selected_row - 1
        };
    }

    pub fn set_visible_databases(&mut self, databases: Vec<String>) {
        self.databases = databases
            .into_iter()
            .map(|name| DatabaseNode {
                name,
                expanded: false,
                tables_expanded: false,
                views_expanded: false,
                entities: None,
            })
            .collect();
        self.selected_row = 0;
    }
}

impl DatabaseVisibilityForm {
    pub fn new(
        connection_id: String,
        all_databases: Vec<String>,
        visible_databases: &[String],
    ) -> Self {
        Self {
            connection_id,
            databases: all_databases
                .into_iter()
                .map(|name| {
                    let checked = visible_databases.iter().any(|visible| visible == &name);
                    DatabaseVisibilityChoice { name, checked }
                })
                .collect(),
            selected: 0,
        }
    }

    pub fn select_next(&mut self) {
        if !self.databases.is_empty() {
            self.selected = (self.selected + 1) % self.databases.len();
        }
    }

    pub fn select_previous(&mut self) {
        if self.databases.is_empty() {
            return;
        }
        self.selected = if self.selected == 0 {
            self.databases.len() - 1
        } else {
            self.selected - 1
        };
    }

    pub fn toggle_selected(&mut self) {
        if let Some(database) = self.databases.get_mut(self.selected) {
            database.checked = !database.checked;
        }
    }

    pub fn selected_databases(&self) -> Vec<String> {
        self.databases
            .iter()
            .filter(|database| database.checked)
            .map(|database| database.name.clone())
            .collect()
    }
}
