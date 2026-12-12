use comrak::nodes::{
    Node, NodeCode, NodeCodeBlock, NodeHeading, NodeTable, NodeTableRow, NodeValue, TableAlignment,
};
use comrak::{format_commonmark, Arena, Options};

pub(super) struct Page<'a> {
    arena: &'a Arena<'a>,
    root: Node<'a>,
}

impl<'a> Page<'a> {
    pub(super) fn new(arena: &'a Arena<'a>) -> Self {
        Self {
            arena,
            root: arena.alloc(NodeValue::Document.into()),
        }
    }

    pub(super) fn heading(&self, level: u8, content: impl IntoIterator<Item = NodeValue>) {
        self.block(NodeValue::Heading(NodeHeading::new(level)), content);
    }

    pub(super) fn paragraph(&self, content: impl IntoIterator<Item = NodeValue>) {
        self.block(NodeValue::Paragraph, content);
    }

    pub(super) fn sql(&self, literal: &str) {
        let block = NodeCodeBlock::fenced("sql", literal);
        self.append(self.root, NodeValue::CodeBlock(Box::new(block)));
    }

    pub(super) fn table<const N: usize>(
        &self,
        headers: [&'static str; N],
        rows: impl IntoIterator<Item = [NodeValue; N]>,
    ) {
        let table = NodeTable::new(vec![TableAlignment::None; N]);
        let node = self.append(self.root, NodeValue::Table(Box::new(table)));
        self.row(node, true, headers.map(text));
        for row in rows {
            self.row(node, false, row);
        }
    }

    pub(super) fn finish(self) -> anyhow::Result<String> {
        let mut options = Options::default();
        options.extension.table = true;
        let mut output = String::new();
        format_commonmark(self.root, &options, &mut output)?;
        Ok(output)
    }

    fn row(&self, table: Node<'a>, header: bool, cells: impl IntoIterator<Item = NodeValue>) {
        let row = self.append(table, NodeValue::TableRow(NodeTableRow::new(header)));
        for value in cells {
            let cell = self.append(row, NodeValue::TableCell);
            // A GFM parser can retain a table escape after parsing a code span with a backslash before a pipe.
            let value = match value {
                NodeValue::Code(code) if code.literal.contains("\\|") => {
                    NodeValue::Text(code.literal.into())
                }
                value => value,
            };
            self.append(cell, value);
        }
    }

    fn block(&self, value: NodeValue, content: impl IntoIterator<Item = NodeValue>) {
        let block = self.append(self.root, value);
        for inline in content {
            self.append(block, inline);
        }
    }

    fn append(&self, parent: Node<'a>, value: NodeValue) -> Node<'a> {
        let node = self.arena.alloc(value.into());
        parent.append(node);
        node
    }
}

pub(super) fn code(value: impl AsRef<str>) -> NodeValue {
    literal_code(one_line(value.as_ref()))
}

pub(super) fn expression(value: &str) -> NodeValue {
    if value.contains(['\r', '\n']) {
        return NodeValue::Text(format!("Escaped SQL {}", one_line(value)).into());
    }
    literal_code(value.into())
}

fn literal_code(value: String) -> NodeValue {
    if value.is_empty() {
        return NodeValue::Text("".into());
    }
    NodeValue::Code(NodeCode::new(value))
}

pub(super) fn text(value: impl AsRef<str>) -> NodeValue {
    NodeValue::Text(one_line(value.as_ref()).into())
}

// Escape literal backslashes first so the line-break markers remain unambiguous.
fn one_line(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
}
