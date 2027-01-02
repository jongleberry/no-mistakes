//! Fields of every class, and which class each `this` means.
//!
//! Collected during the queue index pass, so that no extra program walk is
//! needed. `plan` then decides which of these fields hold a queue.
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{Expression, PropertyKey, TSType};
use oxc_ast::ast_kind::AstKind;
use oxc_span::GetSpan;
use oxc_syntax::operator::AssignmentOperator;
use std::collections::BTreeMap;

mod owners;
#[path = "class_fields/plan.rs"]
mod plan;
#[path = "class_fields/record.rs"]
mod record;
pub(crate) use plan::{FieldQueues, FIELD_ID};

/// One place that gives a field its value.
pub(crate) struct Source<'a> {
    pub value: Option<&'a Expression<'a>>,
    /// A field initializer or a plain assignment in the constructor itself.
    pub direct: bool,
}

#[derive(Default)]
pub(crate) struct Field<'a> {
    /// Offset of the first declaration or write. Makes the field's id.
    pub start: u32,
    pub annotation: Option<&'a TSType<'a>>,
    pub sources: Vec<Source<'a>>,
}

pub(crate) type Fields<'a> = BTreeMap<String, Field<'a>>;

#[derive(Clone, Copy)]
struct Frame {
    class: usize,
    /// `this` is the class itself: a static method, field or block.
    is_static: bool,
    in_constructor: bool,
}

#[derive(Default)]
pub(crate) struct ClassFields<'a> {
    pub owners: owners::Owners,
    pub annotations: Vec<(u32, &'a TSType<'a>)>,
    pub classes: Vec<Fields<'a>>,
    /// The class and staticness behind each `this`, by its offset.
    pub this_classes: FxHashMap<u32, (usize, bool)>,
    /// Classes, and whether it is the static side, with a `this[key] =` write.
    pub computed_writes: FxHashSet<(usize, bool)>,
    open: Vec<usize>,
    /// `None` when `this` is not a class instance.
    frames: Vec<Option<Frame>>,
    /// Span starts of method function values, which keep the method's `this`.
    methods: FxHashSet<u32>,
    /// Target start, assigned value, and whether the operator is `=`.
    pending: Option<(u32, &'a Expression<'a>, bool)>,
}

impl<'a> ClassFields<'a> {
    pub fn enter_node(&mut self, kind: AstKind<'a>) {
        self.note_annotation(kind);
        match kind {
            AstKind::VariableDeclaration(vars) => {
                for decl in &vars.declarations {
                    self.object(decl, vars.kind);
                }
            }
            AstKind::Class(class) => {
                self.class_owner(class);
                self.open.push(self.classes.len());
                self.classes.push(Fields::new());
            }
            AstKind::MethodDefinition(method) => {
                let constructor = method.kind.is_constructor();
                self.methods.insert(method.value.span.start);
                self.push_member(method.r#static, constructor);
            }
            AstKind::PropertyDefinition(property) => {
                if let Some(name) = key_name(&property.key) {
                    self.declare(
                        field_name(name, property.r#static),
                        property.key.span().start,
                        property
                            .type_annotation
                            .as_deref()
                            .map(|a| &a.type_annotation),
                        property.value.as_ref().map(|value| Source {
                            value: Some(value),
                            direct: true,
                        }),
                    );
                }
                self.push_member(property.r#static, false);
            }
            AstKind::AccessorProperty(property) => self.push_member(property.r#static, false),
            // A static block initializes the class, as a constructor does an instance.
            AstKind::StaticBlock(_) => self.push_member(true, true),
            AstKind::Function(function) => {
                let frame = if self.methods.contains(&function.span.start) {
                    self.frame()
                } else {
                    None
                };
                self.frames.push(frame);
            }
            AstKind::ArrowFunctionExpression(_) => {
                let frame = self.frame().map(|frame| Frame {
                    in_constructor: false,
                    ..frame
                });
                self.frames.push(frame);
            }
            AstKind::FormalParameter(param)
                if param.accessibility.is_some() || param.readonly || param.r#override =>
            {
                let constructor = self.frame().is_some_and(|frame| frame.in_constructor);
                if let (true, Some(id)) = (constructor, param.pattern.get_binding_identifier()) {
                    // The caller decides the value, so it never proves a queue by itself.
                    self.declare(
                        id.name.to_string(),
                        id.span.start,
                        param.type_annotation.as_deref().map(|a| &a.type_annotation),
                        Some(Source {
                            value: param.initializer.as_deref(),
                            direct: false,
                        }),
                    );
                }
            }
            AstKind::ThisExpression(this) => {
                if let Some(frame) = self.frame() {
                    self.this_classes
                        .insert(this.span.start, (frame.class, frame.is_static));
                }
            }
            AstKind::AssignmentExpression(assignment) => {
                self.pending = Some((
                    assignment.left.span().start,
                    &assignment.right,
                    assignment.operator == AssignmentOperator::Assign,
                ));
            }
            _ => {}
        }
    }

    pub fn leave_node(&mut self, kind: AstKind<'a>) {
        match kind {
            AstKind::Class(_) => {
                self.open.pop();
            }
            AstKind::MethodDefinition(_)
            | AstKind::PropertyDefinition(_)
            | AstKind::AccessorProperty(_)
            | AstKind::StaticBlock(_)
            | AstKind::Function(_)
            | AstKind::ArrowFunctionExpression(_) => {
                self.frames.pop();
            }
            _ => {}
        }
    }

    fn frame(&self) -> Option<Frame> {
        self.frames.last().copied().flatten()
    }

    fn push_member(&mut self, is_static: bool, in_constructor: bool) {
        let frame = self.open.last().map(|&class| Frame {
            class,
            is_static,
            in_constructor,
        });
        self.frames.push(frame);
    }
}

fn key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::PrivateIdentifier(id) => Some(format!("#{}", id.name)),
        _ => static_property_key_name(key).map(std::borrow::Cow::into_owned),
    }
}

/// Static fields are kept apart with a `"static "` prefix (a quoted key can
/// hold a space).
fn field_name(name: String, is_static: bool) -> String {
    if is_static {
        format!("static {name}")
    } else {
        name
    }
}
