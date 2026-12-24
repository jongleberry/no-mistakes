use super::{SqlSchemaEvent, SqlSchemaEventKind};

impl SqlSchemaEvent {
    pub fn at(line: usize, source_order: Vec<usize>, kind: SqlSchemaEventKind) -> Self {
        Self {
            line,
            position_column: 1,
            execution_position: None,
            search_path: None,
            source_order,
            beside_unread: false,
            kind,
        }
    }

    pub fn position(&self) -> (usize, usize) {
        (self.line, self.position_column.max(1))
    }

    pub fn execution_position(&self) -> (usize, usize) {
        self.execution_position.unwrap_or_else(|| self.position())
    }

    pub fn precedes_write(&self, line: usize, column: usize) -> bool {
        self.execution_position() < (line, column)
    }
}
