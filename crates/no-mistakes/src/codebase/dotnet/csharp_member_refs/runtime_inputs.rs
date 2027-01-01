use tree_sitter::Node;

/// A project can observe another compilation without importing any of its
/// types. Collect method groups as well as calls, including static imports.
#[derive(Debug, Default, Clone)]
pub(crate) struct RuntimeInputs {
    unknown: bool,
    sources: Vec<String>,
}

impl RuntimeInputs {
    pub(super) fn observe(&mut self, node: Node<'_>, source: &str) {
        if self.unknown {
            return;
        }
        let name = source[node.byte_range()].trim_start_matches('@');
        match name {
            "ReadAllText" | "ReadAllTextAsync" | "ReadAllBytes" | "ReadAllBytesAsync"
            | "ReadLines" | "ReadLinesAsync" | "ReadAllLines" | "ReadAllLinesAsync"
            | "OpenRead" | "OpenText" | "Open" | "OpenHandle" | "StreamReader" | "FileStream"
            | "FileInfo" | "FileSystemWatcher" => {
                if let Some(path) = literal_path(node, source) {
                    let lower = path.to_ascii_lowercase();
                    if lower.ends_with(".cs") {
                        self.sources.push(path.to_owned());
                    } else if lower.ends_with(".dll") || lower.ends_with(".exe") {
                        self.unknown = true;
                    }
                } else {
                    self.unknown = true;
                }
            }
            "EnumerateFiles"
            | "GetFiles"
            | "EnumerateFileSystemEntries"
            | "GetFileSystemEntries"
            | "EnumerateFileSystemInfos"
            | "GetFileSystemInfos"
            | "ProcessStartInfo"
            | "Start"
            | "Load"
            | "LoadFrom"
            | "LoadFile"
            | "LoadFromAssemblyPath"
            | "LoadFromStream"
            | "LoadFromAssemblyName"
            | "UnsafeLoadFrom"
            | "ReflectionOnlyLoad"
            | "ReflectionOnlyLoadFrom" => self.unknown = true,
            _ => {}
        }
    }

    pub(crate) fn may_read(&self, filename: &str) -> bool {
        self.unknown
            || self
                .sources
                .iter()
                .any(|name| name.eq_ignore_ascii_case(filename))
    }
}

// A dynamic argument can be a helper result, a value passed from another
// file, or a path assembled at runtime. Only trust a plain literal argument.
fn literal_path<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let mut call = node.parent()?;
    if call.kind() == "member_access_expression" && call.child_by_field_name("name") == Some(node) {
        call = call.parent()?;
    }
    if !matches!(
        call.kind(),
        "invocation_expression" | "object_creation_expression"
    ) {
        return None;
    }
    let arg = call.child_by_field_name("arguments")?.named_child(0)?;
    let value = arg.named_child(0)?;
    if value.kind() != "string_literal" {
        return None;
    }
    let path = source[value.byte_range()]
        .strip_prefix('"')?
        .strip_suffix('"')?;
    if path.contains('\\') {
        return None;
    }
    path.rsplit('/').next()
}
