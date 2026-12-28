use super::extract::{literal_object, VitestImports};
use super::{spreads, ExcludeArray, Imports, SpreadImport};
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::{ObjectExpression, ObjectPropertyKind};
use rustc_hash::FxHashSet;

#[derive(Clone)]
pub enum Export {
    Array(FxHashSet<String>),
    Object { test: Candidate, exclude: Candidate },
}

#[derive(Clone)]
enum Write {
    Set(ExcludeArray),
    Clear,
    Unknown,
    Import {
        import: SpreadImport,
        line: usize,
        key: Key,
    },
}

#[derive(Clone, Copy)]
enum Key {
    Test,
    Exclude,
}

// Keep property order until the session resolves relative imports. A new
// test object clears the previous exclude even when it has no list of its own.
#[derive(Clone, Default)]
pub struct Candidate(Vec<Write>);

impl Candidate {
    pub fn imports(&self) -> impl Iterator<Item = &SpreadImport> {
        self.0.iter().flat_map(|write| match write {
            Write::Import { import, .. } => std::slice::from_ref(import),
            Write::Set(array) => array.imports.as_slice(),
            _ => &[],
        })
    }

    pub fn resolve(&self, imports: Option<&Imports>) -> Option<ExcludeArray> {
        let mut value = None;
        for write in &self.0 {
            if let Write::Import { import, line, key } = write {
                if let Some(Export::Object { test, exclude }) =
                    imports.and_then(|map| map.get(import))
                {
                    let object = match key {
                        Key::Test => test,
                        Key::Exclude => exclude,
                    };
                    for item in &object.0 {
                        item.apply(&mut value, Some(*line));
                    }
                    continue;
                }
            }
            write.apply(&mut value, None);
        }
        value
    }
}

impl Write {
    fn apply(&self, value: &mut Option<ExcludeArray>, imported_line: Option<usize>) {
        match self {
            Self::Clear => *value = None,
            Self::Set(array) => {
                let mut array = array.clone();
                if let Some(line) = imported_line {
                    // An imported object's own imports are relative to its declaring file.
                    array.line = line;
                    array.unknown |= !array.imports.is_empty();
                    array.imports.clear();
                }
                *value = Some(array);
            }
            Self::Unknown | Self::Import { .. } => {
                if let Some(array) = value {
                    array.uncertain_override = true;
                }
            }
        }
    }
}

// Repeated spreads of earlier bindings can expand exponentially.
const MAX_EXPANSIONS: usize = 128;

impl<'a> VitestImports<'_, 'a> {
    pub(super) fn object_export(&self, object: &'a ObjectExpression<'a>, source: &str) -> Export {
        Export::Object {
            test: self.project(object, source),
            exclude: self.writes(object, Key::Exclude, source, &mut { MAX_EXPANSIONS }),
        }
    }

    pub(super) fn project(&self, object: &'a ObjectExpression<'a>, source: &str) -> Candidate {
        self.writes(object, Key::Test, source, &mut { MAX_EXPANSIONS })
    }

    fn writes(
        &self,
        object: &'a ObjectExpression<'a>,
        key: Key,
        source: &str,
        remaining: &mut usize,
    ) -> Candidate {
        let name = match key {
            Key::Test => "test",
            Key::Exclude => "exclude",
        };
        let mut writes = Vec::new();
        for member in &object.properties {
            match member {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    match spreads::read(
                        &spread.argument,
                        self.semantic,
                        &self.relative,
                        literal_object,
                    ) {
                        spreads::Spread::Literal(inner) if *remaining > 0 => {
                            *remaining -= 1;
                            writes.extend(self.writes(inner, key, source, remaining).0);
                        }
                        spreads::Spread::Imported(import) => writes.push(Write::Import {
                            import,
                            key,
                            line: byte_offset_to_line(source, spread.span.start as usize) as usize,
                        }),
                        _ => writes.push(Write::Unknown),
                    }
                }
                ObjectPropertyKind::ObjectProperty(prop) => {
                    if prop.key.static_name().is_some_and(|key| key != name) {
                        continue;
                    }
                    writes.clear();
                    writes.push(Write::Clear);
                    if prop.key.static_name().is_none() {
                        continue;
                    }
                    match key {
                        Key::Test => {
                            if let Some(test) = literal_object(&prop.value) {
                                writes.extend(self.writes(test, Key::Exclude, source, remaining).0);
                            }
                        }
                        Key::Exclude => {
                            if let Some(array) = self.exclude_array(prop, source) {
                                writes.push(Write::Set(array));
                            }
                        }
                    }
                }
                ObjectPropertyKind::MethodProperty(prop) => {
                    if prop.key.static_name().is_none_or(|key| key == name) {
                        writes.clear();
                        writes.push(Write::Clear);
                    }
                }
            }
        }
        Candidate(writes)
    }
}
