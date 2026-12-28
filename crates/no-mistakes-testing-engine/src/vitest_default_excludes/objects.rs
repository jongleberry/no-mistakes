use super::extract::{literal_object, VitestImports};
use super::{spreads, ExcludeArray, SpreadImport};
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectProperty, ObjectPropertyKind};
use rustc_hash::FxHashSet;

#[derive(Clone)]
pub enum Export {
    Array(FxHashSet<String>),
    Object {
        test: Candidate,
        exclude: Candidate,
        root_projects: Candidate,
        projects: Candidate,
    },
}

#[derive(Clone)]
enum Write {
    Set(ExcludeArray),
    Projects(Vec<Candidate>),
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
    RootProjects,
    Projects,
}

// Keep property order until the session resolves relative imports. A new
// test object clears the previous exclude even when it has no list of its own.
#[derive(Clone, Default)]
pub struct Candidate(Vec<Write>);

#[path = "resolution.rs"]
mod resolution;

// Repeated spreads of earlier bindings can expand exponentially.
const MAX_EXPANSIONS: usize = 128;

impl<'a> VitestImports<'_, 'a> {
    pub(super) fn object_export(&self, object: &'a ObjectExpression<'a>, source: &str) -> Export {
        Export::Object {
            test: self.project(object, source),
            root_projects: self.inline_projects(object, source),
            projects: self.writes(object, Key::Projects, source, &mut { MAX_EXPANSIONS }),
            exclude: self.writes(object, Key::Exclude, source, &mut { MAX_EXPANSIONS }),
        }
    }

    pub(super) fn project(&self, object: &'a ObjectExpression<'a>, source: &str) -> Candidate {
        self.writes(object, Key::Test, source, &mut { MAX_EXPANSIONS })
    }

    pub(super) fn inline_projects(
        &self,
        object: &'a ObjectExpression<'a>,
        source: &str,
    ) -> Candidate {
        self.writes(object, Key::RootProjects, source, &mut { MAX_EXPANSIONS })
    }

    fn property_writes(
        &self,
        prop: &'a ObjectProperty<'a>,
        key: Key,
        source: &str,
        remaining: &mut usize,
    ) -> Vec<Write> {
        match key {
            Key::Test | Key::RootProjects => {
                let Some(test) = literal_object(&prop.value) else {
                    return Vec::new();
                };
                let child = match key {
                    Key::Test => Key::Exclude,
                    _ => Key::Projects,
                };
                self.writes(test, child, source, remaining).0
            }
            Key::Exclude => self
                .exclude_array(prop, source)
                .map(Write::Set)
                .into_iter()
                .collect(),
            Key::Projects => {
                let Expression::ArrayExpression(array) = unwrap_ts_wrappers(&prop.value) else {
                    return Vec::new();
                };
                let projects = array
                    .elements
                    .iter()
                    .filter_map(|entry| {
                        let object = self.config_object(entry.as_expression()?)?;
                        Some(self.project(object, source))
                    })
                    .collect();
                vec![Write::Projects(projects)]
            }
        }
    }

    fn writes(
        &self,
        object: &'a ObjectExpression<'a>,
        key: Key,
        source: &str,
        remaining: &mut usize,
    ) -> Candidate {
        let name = match key {
            Key::Test | Key::RootProjects => "test",
            Key::Projects => "projects",
            Key::Exclude => "exclude",
        };
        let mut writes = Vec::new();
        for member in &object.properties {
            match member {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    match spreads::read(
                        &spread.argument,
                        self,
                        literal_object,
                        super::copies::safe_object,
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
                    writes.extend(self.property_writes(prop, key, source, remaining));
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
