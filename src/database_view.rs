use crate::{
    connections::Connection,
    db::{DatabaseEntity, TableData, TableProperties},
    settings::{DatabaseNavigationSelection, DatabaseNavigationSettings},
};

#[derive(Debug, Clone)]
pub struct DatabaseViewState {
    pub connection: Connection,
    pub focus: DatabaseFocus,
    pub left_tab: LeftTab,
    pub navigation_filter: String,
    pub is_filtering_navigation: bool,
    pub workspace_tab: WorkspaceTab,
    pub table_properties_tab: TablePropertiesTab,
    pub selected_entity: Option<SelectedEntity>,
    pub selected_table_properties: Option<TableProperties>,
    pub selected_table_data: Option<TableData>,
    pub is_loading_table_data: bool,
    pub table_loading_frame: usize,
    pub selected_data_row: usize,
    pub selected_data_column: usize,
    pub data_row_offset: usize,
    pub data_column_offset: usize,
    pub data_visible_row_count: usize,
    pub table_count: Option<usize>,
    pub column_order: Vec<String>,
    pub hidden_columns: Vec<String>,
    pub table_columns_changed: bool,
    pub table_filter: String,
    pub table_sort: String,
    pub pending_edits: Vec<PendingTableEdit>,
    pub pending_deletes: Vec<PendingTableDelete>,
    pub pending_inserts: Vec<PendingTableInsert>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TablePropertiesTab {
    Structure,
    Indexes,
    Info,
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

#[derive(Debug, Clone)]
pub struct TableColumnsForm {
    pub columns: Vec<TableColumnChoice>,
    pub selected: usize,
}

#[derive(Debug, Clone)]
pub struct TableColumnChoice {
    pub name: String,
    pub visible: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableQueryFocus {
    Filter,
    Sort,
}

#[derive(Debug, Clone)]
pub struct TableQueryForm {
    pub filter: String,
    pub sort: String,
    pub filter_cursor: usize,
    pub sort_cursor: usize,
    pub focus: TableQueryFocus,
    pub columns: Vec<String>,
    pub completion_open: bool,
    pub completion_selected: usize,
}

#[derive(Debug, Clone)]
pub struct CellEditForm {
    pub database: String,
    pub entity: String,
    pub field_name: String,
    pub data_type: String,
    pub original_value: Option<String>,
    pub value: String,
    pub cursor: usize,
    pub null_value: bool,
    pub row_index: usize,
    pub column_index: usize,
    pub pk_values: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct NewRowForm {
    pub database: String,
    pub entity: String,
    pub fields: Vec<NewRowField>,
    pub selected: usize,
    pub action_menu_open: bool,
}

#[derive(Debug, Clone)]
pub struct NewRowField {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub value: String,
    pub cursor: usize,
    pub null_value: bool,
}

#[derive(Debug, Clone)]
pub struct PendingTableEdit {
    pub database: String,
    pub entity: String,
    pub field_name: String,
    pub data_type: String,
    pub row_index: usize,
    pub column_index: usize,
    pub new_value: Option<String>,
    pub pk_values: Vec<(String, String)>,
    pub sql: String,
}

#[derive(Debug, Clone)]
pub struct PendingTableDelete {
    pub database: String,
    pub entity: String,
    pub row_index: usize,
    pub pk_values: Vec<(String, String)>,
    pub sql: String,
}

#[derive(Debug, Clone)]
pub struct PendingTableInsert {
    pub database: String,
    pub entity: String,
    pub values: Vec<(String, Option<String>)>,
    pub sql: String,
}

#[derive(Debug, Clone)]
pub enum PendingTableChange {
    Edit(PendingTableEdit),
    Delete(PendingTableDelete),
    Insert(PendingTableInsert),
}

impl PendingTableChange {
    pub fn database(&self) -> &str {
        match self {
            Self::Edit(edit) => &edit.database,
            Self::Delete(delete) => &delete.database,
            Self::Insert(insert) => &insert.database,
        }
    }

    pub fn sql(&self) -> &str {
        match self {
            Self::Edit(edit) => &edit.sql,
            Self::Delete(delete) => &delete.sql,
            Self::Insert(insert) => &insert.sql,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PendingTableEditsForm {
    pub changes: Vec<PendingTableChange>,
    pub selected: usize,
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
            navigation_filter: String::new(),
            is_filtering_navigation: false,
            workspace_tab: WorkspaceTab::Data,
            table_properties_tab: TablePropertiesTab::Structure,
            selected_entity: None,
            selected_table_properties: None,
            selected_table_data: None,
            is_loading_table_data: false,
            table_loading_frame: 0,
            selected_data_row: 0,
            selected_data_column: 0,
            data_row_offset: 0,
            data_column_offset: 0,
            data_visible_row_count: 1,
            table_count: None,
            column_order: Vec::new(),
            hidden_columns: Vec::new(),
            table_columns_changed: false,
            table_filter: String::new(),
            table_sort: String::new(),
            pending_edits: Vec::new(),
            pending_deletes: Vec::new(),
            pending_inserts: Vec::new(),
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
        if !self.navigation_filter.is_empty() {
            return self.filtered_rows();
        }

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

    fn filtered_rows(&self) -> Vec<DatabaseRow> {
        let filter = self.navigation_filter.to_lowercase();
        let mut rows = Vec::new();

        for (database_index, database) in self.databases.iter().enumerate() {
            let database_matches = database.name.to_lowercase().contains(&filter);
            let entities = database.entities.as_deref().unwrap_or(&[]);
            let matching_tables = entities
                .iter()
                .enumerate()
                .filter(|(_, entity)| {
                    entity.kind == crate::db::DatabaseEntityKind::Table
                        && entity.name.to_lowercase().contains(&filter)
                })
                .map(|(entity_index, _)| entity_index)
                .collect::<Vec<_>>();
            let matching_views = entities
                .iter()
                .enumerate()
                .filter(|(_, entity)| {
                    entity.kind == crate::db::DatabaseEntityKind::View
                        && entity.name.to_lowercase().contains(&filter)
                })
                .map(|(entity_index, _)| entity_index)
                .collect::<Vec<_>>();

            if !database_matches && matching_tables.is_empty() && matching_views.is_empty() {
                continue;
            }

            rows.push(DatabaseRow::Database(database_index));
            if !matching_tables.is_empty() {
                rows.push(DatabaseRow::TablesGroup(database_index));
                rows.extend(
                    matching_tables
                        .into_iter()
                        .map(|entity_index| DatabaseRow::Table(database_index, entity_index)),
                );
            }
            if !matching_views.is_empty() {
                rows.push(DatabaseRow::ViewsGroup(database_index));
                rows.extend(
                    matching_views
                        .into_iter()
                        .map(|entity_index| DatabaseRow::View(database_index, entity_index)),
                );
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
        self.reset_navigation_filter();
    }

    pub fn apply_navigation_settings(&mut self, settings: &DatabaseNavigationSettings) {
        for database in &mut self.databases {
            database.expanded = settings
                .expanded_databases
                .iter()
                .any(|name| name == &database.name);
            database.tables_expanded = settings
                .expanded_tables
                .iter()
                .any(|name| name == &database.name);
            database.views_expanded = settings
                .expanded_views
                .iter()
                .any(|name| name == &database.name);
        }
        if let Some(selection) = &settings.selected {
            if !self.select_navigation_selection(selection) {
                self.selected_row = settings.selected_row;
                self.clamp_selected_row();
            }
        } else {
            self.selected_row = settings.selected_row;
            self.clamp_selected_row();
        }
    }

    pub fn navigation_settings(&self) -> DatabaseNavigationSettings {
        DatabaseNavigationSettings {
            expanded_databases: self
                .databases
                .iter()
                .filter(|database| database.expanded)
                .map(|database| database.name.clone())
                .collect(),
            expanded_tables: self
                .databases
                .iter()
                .filter(|database| database.tables_expanded)
                .map(|database| database.name.clone())
                .collect(),
            expanded_views: self
                .databases
                .iter()
                .filter(|database| database.views_expanded)
                .map(|database| database.name.clone())
                .collect(),
            selected: self.selected_navigation_selection(),
            selected_row: self.selected_row,
        }
    }

    fn selected_navigation_selection(&self) -> Option<DatabaseNavigationSelection> {
        let row = self.rows().get(self.selected_row).copied()?;
        match row {
            DatabaseRow::Database(database_index) => {
                self.databases
                    .get(database_index)
                    .map(|database| DatabaseNavigationSelection {
                        database: database.name.clone(),
                        kind: "database".to_string(),
                        entity: String::new(),
                    })
            }
            DatabaseRow::TablesGroup(database_index) => {
                self.databases
                    .get(database_index)
                    .map(|database| DatabaseNavigationSelection {
                        database: database.name.clone(),
                        kind: "tables".to_string(),
                        entity: String::new(),
                    })
            }
            DatabaseRow::ViewsGroup(database_index) => {
                self.databases
                    .get(database_index)
                    .map(|database| DatabaseNavigationSelection {
                        database: database.name.clone(),
                        kind: "views".to_string(),
                        entity: String::new(),
                    })
            }
            DatabaseRow::Table(database_index, entity_index)
            | DatabaseRow::View(database_index, entity_index) => {
                let database = self.databases.get(database_index)?;
                let entity = database.entities.as_ref()?.get(entity_index)?;
                Some(DatabaseNavigationSelection {
                    database: database.name.clone(),
                    kind: match entity.kind {
                        crate::db::DatabaseEntityKind::Table => "table",
                        crate::db::DatabaseEntityKind::View => "view",
                    }
                    .to_string(),
                    entity: entity.name.clone(),
                })
            }
        }
    }

    fn select_navigation_selection(&mut self, selection: &DatabaseNavigationSelection) -> bool {
        let Some(row_index) = self.rows().iter().position(|row| match row {
            DatabaseRow::Database(database_index) => {
                selection.kind == "database"
                    && self
                        .databases
                        .get(*database_index)
                        .is_some_and(|database| database.name == selection.database)
            }
            DatabaseRow::TablesGroup(database_index) => {
                selection.kind == "tables"
                    && self
                        .databases
                        .get(*database_index)
                        .is_some_and(|database| database.name == selection.database)
            }
            DatabaseRow::ViewsGroup(database_index) => {
                selection.kind == "views"
                    && self
                        .databases
                        .get(*database_index)
                        .is_some_and(|database| database.name == selection.database)
            }
            DatabaseRow::Table(database_index, entity_index)
            | DatabaseRow::View(database_index, entity_index) => {
                let Some(database) = self.databases.get(*database_index) else {
                    return false;
                };
                if database.name != selection.database {
                    return false;
                }
                let Some(entity) = database
                    .entities
                    .as_ref()
                    .and_then(|entities| entities.get(*entity_index))
                else {
                    return false;
                };
                entity.name == selection.entity
                    && matches!(
                        (selection.kind.as_str(), entity.kind),
                        ("table", crate::db::DatabaseEntityKind::Table)
                            | ("view", crate::db::DatabaseEntityKind::View)
                    )
            }
        }) else {
            return false;
        };

        self.selected_row = row_index;
        true
    }

    pub fn clamp_selected_row(&mut self) {
        let row_count = self.rows().len();
        if row_count == 0 {
            self.selected_row = 0;
        } else {
            self.selected_row = self.selected_row.min(row_count - 1);
        }
    }

    pub fn collapse_selected_directory(&mut self) {
        let Some(selected_row) = self.rows().get(self.selected_row).copied() else {
            return;
        };

        match selected_row {
            DatabaseRow::Database(database_index) => {
                if let Some(database) = self.databases.get_mut(database_index) {
                    database.expanded = false;
                }
            }
            DatabaseRow::TablesGroup(database_index) => {
                if let Some(database) = self.databases.get_mut(database_index) {
                    if database.tables_expanded {
                        database.tables_expanded = false;
                    } else {
                        database.expanded = false;
                    }
                }
            }
            DatabaseRow::ViewsGroup(database_index) => {
                if let Some(database) = self.databases.get_mut(database_index) {
                    if database.views_expanded {
                        database.views_expanded = false;
                    } else {
                        database.expanded = false;
                    }
                }
            }
            DatabaseRow::Table(database_index, _) => {
                if let Some(database) = self.databases.get_mut(database_index) {
                    database.tables_expanded = false;
                }
            }
            DatabaseRow::View(database_index, _) => {
                if let Some(database) = self.databases.get_mut(database_index) {
                    database.views_expanded = false;
                }
            }
        }

        self.clamp_selected_row();
    }

    pub fn reset_navigation_filter(&mut self) {
        self.navigation_filter.clear();
        self.is_filtering_navigation = false;
    }

    pub fn reset_filter_and_reveal_entity(&mut self, database_index: usize, entity_index: usize) {
        self.reset_navigation_filter();

        let Some(database) = self.databases.get_mut(database_index) else {
            return;
        };
        let Some(entity) = database
            .entities
            .as_ref()
            .and_then(|entities| entities.get(entity_index))
        else {
            return;
        };

        database.expanded = true;
        match entity.kind {
            crate::db::DatabaseEntityKind::Table => database.tables_expanded = true,
            crate::db::DatabaseEntityKind::View => database.views_expanded = true,
        }

        self.selected_row = self
            .rows()
            .iter()
            .position(|row| match row {
                DatabaseRow::Table(row_database_index, row_entity_index)
                | DatabaseRow::View(row_database_index, row_entity_index) => {
                    *row_database_index == database_index && *row_entity_index == entity_index
                }
                _ => false,
            })
            .unwrap_or(self.selected_row);
    }
}

impl TableColumnsForm {
    pub fn new(columns: Vec<String>, hidden_columns: &[String]) -> Self {
        Self {
            columns: columns
                .into_iter()
                .map(|name| {
                    let visible = !hidden_columns.iter().any(|hidden| hidden == &name);
                    TableColumnChoice { name, visible }
                })
                .collect(),
            selected: 0,
        }
    }

    pub fn select_next(&mut self) {
        if !self.columns.is_empty() {
            self.selected = (self.selected + 1) % self.columns.len();
        }
    }

    pub fn select_previous(&mut self) {
        if self.columns.is_empty() {
            return;
        }
        self.selected = if self.selected == 0 {
            self.columns.len() - 1
        } else {
            self.selected - 1
        };
    }

    pub fn toggle_selected(&mut self) {
        if let Some(column) = self.columns.get_mut(self.selected) {
            column.visible = !column.visible;
        }
    }

    pub fn move_selected_down(&mut self) {
        if self.selected + 1 < self.columns.len() {
            self.columns.swap(self.selected, self.selected + 1);
            self.selected += 1;
        }
    }

    pub fn move_selected_up(&mut self) {
        if self.selected > 0 {
            self.columns.swap(self.selected, self.selected - 1);
            self.selected -= 1;
        }
    }

    pub fn column_order(&self) -> Vec<String> {
        self.columns
            .iter()
            .map(|column| column.name.clone())
            .collect()
    }

    pub fn hidden_columns(&self) -> Vec<String> {
        self.columns
            .iter()
            .filter(|column| !column.visible)
            .map(|column| column.name.clone())
            .collect()
    }
}

impl TableQueryForm {
    pub fn new(filter: String, sort: String, columns: Vec<String>) -> Self {
        Self {
            filter_cursor: filter.len(),
            sort_cursor: sort.len(),
            filter,
            sort,
            focus: TableQueryFocus::Filter,
            columns,
            completion_open: false,
            completion_selected: 0,
        }
    }
}

impl PendingTableEditsForm {
    pub fn new(changes: Vec<PendingTableChange>) -> Self {
        Self {
            changes,
            selected: 0,
        }
    }

    pub fn select_next(&mut self) {
        if self.changes.is_empty() {
            self.selected = 0;
        } else {
            self.selected = (self.selected + 1) % self.changes.len();
        }
    }

    pub fn select_previous(&mut self) {
        if self.changes.is_empty() {
            self.selected = 0;
        } else if self.selected == 0 {
            self.selected = self.changes.len() - 1;
        } else {
            self.selected -= 1;
        }
    }

    pub fn remove_selected(&mut self) {
        if self.changes.is_empty() {
            self.selected = 0;
            return;
        }
        self.changes.remove(self.selected);
        if self.selected >= self.changes.len() {
            self.selected = self.changes.len().saturating_sub(1);
        }
    }
}

impl NewRowForm {
    pub fn selected_field_mut(&mut self) -> Option<&mut NewRowField> {
        self.fields.get_mut(self.selected)
    }

    pub fn select_next(&mut self) {
        if !self.fields.is_empty() {
            self.selected = (self.selected + 1) % self.fields.len();
        }
    }

    pub fn select_previous(&mut self) {
        if self.fields.is_empty() {
            self.selected = 0;
        } else if self.selected == 0 {
            self.selected = self.fields.len() - 1;
        } else {
            self.selected -= 1;
        }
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
