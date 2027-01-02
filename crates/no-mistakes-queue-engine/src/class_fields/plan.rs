//! Which class fields hold a queue, decided before the main walk.
//!
//! A field with exactly one source of its value, a known queue, is bound like a
//! variable. A field that is a queue but has no known source is unresolved. An
//! untyped field set from one other call is kept for `publish` only. Any other
//! field is left alone.
use super::{ClassFields, Field, Source};
use no_mistakes_rule_kernel::config::queues::QueueFactoryRoles;
use no_mistakes_ts_analysis::ts_queues::object_bindings::ObjectBindings;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, Program};
use oxc_span::GetSpan;

mod broadcast;
mod kind;
use kind::{Kind, Names};

/// Keeps field ids apart from declaration ids, which are source offsets.
pub(crate) const FIELD_ID: u32 = 1 << 31;

/// A field whose one source is bound after the walk, when every module
/// constant and queue declaration is known.
pub(crate) struct KnownField<'a> {
    pub name: String,
    pub id: u32,
    pub value: &'a Expression<'a>,
    pub typed: bool,
}

#[derive(Default)]
pub(crate) struct FieldQueues<'a> {
    this_classes: FxHashMap<u32, (usize, bool)>,
    pub owners: super::owners::Owners,
    pub reassigned: FxHashSet<u32>,
    pub ids: Vec<FxHashMap<String, u32>>,
    pub imported_types: FxHashMap<u32, Vec<crate::publishers::Import>>,
    pub publish_only: FxHashSet<u32>,
    pub broadcast_types: FxHashSet<u32>,
    /// Calls and constructors are candidates only for publish, never ordinary enqueue.
    pub publish_calls: FxHashMap<u32, &'a Expression<'a>>,
    pub ordinary: Vec<(usize, String)>,
    pub known: Vec<KnownField<'a>>,
    pub unresolved: Vec<u32>,
    pub flows: Vec<u32>,
    /// Untyped import aliases and member read IDs. Recording a read once
    /// avoids duplicate candidates for uncertain local receivers.
    pub maybe_imported: FxHashSet<u32>,
    /// Starts of the `new` expressions that a variable or field owns.
    pub claimed: FxHashSet<u32>,
}

impl<'a> FieldQueues<'a> {
    pub fn plan(
        fields: ClassFields<'a>,
        program: &Program<'a>,
        roles: &QueueFactoryRoles,
        factory_names: &[String],
        bindings: &ObjectBindings<'a>,
        scope: Option<&oxc_semantic::Scoping>,
    ) -> Self {
        let mut planned = Self {
            owners: fields.owners,
            this_classes: fields.this_classes,
            ..Self::default()
        };
        if fields.annotations.is_empty() && fields.classes.iter().all(|class| class.is_empty()) {
            return planned;
        }
        let mut names = Names {
            scope,
            requires: no_mistakes_ts_facts::commonjs::Requires::new(scope),
            ..Default::default()
        };
        names.collect(program, roles, factory_names);
        for (id, ty) in fields.annotations {
            names.broadcast.record(ty, scope, id, &mut planned);
        }
        for (index, class) in fields.classes.into_iter().enumerate() {
            let mut ids = FxHashMap::default();
            for (name, mut field) in class {
                let id = FIELD_ID | field.start;
                let is_static = name.starts_with("static ");
                if fields.computed_writes.contains(&(index, is_static)) {
                    // Any field may be the one written, so none has one source.
                    field.sources.push(Source {
                        value: None,
                        direct: false,
                    });
                }
                if let Some(ty) = field.annotation {
                    names.broadcast.record(ty, scope, id, &mut planned);
                }
                if field.sources.len() > 1 || field.sources.iter().any(|source| !source.direct) {
                    planned.reassigned.insert(id);
                }
                if field
                    .direct_value()
                    .is_some_and(|value| names.ordinary(value, bindings))
                {
                    planned.ordinary.push((index, name));
                    continue;
                }
                if planned.add(&names, bindings, &name, id, field) {
                    ids.insert(name, id);
                } else if planned.imported_types.contains_key(&id) {
                    planned.publish_only.insert(id);
                    ids.insert(name, id);
                }
            }
            planned.ids.push(ids);
        }
        planned
    }

    fn add(
        &mut self,
        names: &Names<'_>,
        bindings: &ObjectBindings<'a>,
        name: &str,
        id: u32,
        field: Field<'a>,
    ) -> bool {
        let typed = self.broadcast_types.contains(&id)
            || field.annotation.is_some_and(|ty| names.is_queue_type(ty));
        if let Some(value) = field.direct_value() {
            let value = value.get_inner_expression();
            let kind = names.kind(value, bindings, 0);
            if kind == Kind::Other
                && !typed
                && matches!(
                    value,
                    Expression::NewExpression(_) | Expression::CallExpression(_)
                )
            {
                self.publish_calls.insert(id, value);
                return true;
            }
            if kind != Kind::Other {
                if matches!(value, Expression::NewExpression(_)) {
                    self.claimed.insert(value.span().start);
                }
                if kind == Kind::Imported && !typed {
                    self.maybe_imported.insert(id);
                }
                if kind == Kind::Flow {
                    self.flows.push(id);
                }
                self.known.push(KnownField {
                    name: name.to_string(),
                    id,
                    value,
                    typed,
                });
                return true;
            }
        }
        let constructs = field
            .sources
            .iter()
            .filter_map(|source| source.value)
            .any(|value| names.constructs(value, bindings));
        if typed || constructs {
            self.unresolved.push(id);
        }
        typed || constructs
    }

    /// The field id behind `this.<field>`, when that field is a queue.
    pub fn receiver(&self, expr: &Expression<'_>) -> Option<u32> {
        self.field_id(expr)
            .filter(|id| !self.publish_calls.contains_key(id) && !self.publish_only.contains(id))
    }

    pub fn field_id(&self, expr: &Expression<'_>) -> Option<u32> {
        let (object, name) = match unwrap_ts_wrappers(expr) {
            Expression::StaticMemberExpression(member) => (
                &member.object,
                std::borrow::Cow::Borrowed(member.property.name.as_str()),
            ),
            Expression::PrivateFieldExpression(member) => (
                &member.object,
                std::borrow::Cow::Owned(format!("#{}", member.field.name)),
            ),
            _ => return None,
        };
        let Expression::ThisExpression(this) = unwrap_ts_wrappers(object) else {
            return None;
        };
        let &(class, is_static) = self.this_classes.get(&this.span.start)?;
        let ids = self.ids.get(class)?;
        if is_static {
            ids.get(&format!("static {name}")).copied()
        } else {
            ids.get(name.as_ref()).copied()
        }
    }
}
