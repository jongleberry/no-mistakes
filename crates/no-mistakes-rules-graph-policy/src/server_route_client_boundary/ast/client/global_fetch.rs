mod parts;

use oxc_ast::ast::{
    Argument, AssignmentTarget, BindingPattern, CallExpression, Expression, IdentifierReference,
    Program, SimpleAssignmentTarget, VariableDeclaration, VariableDeclarationKind,
    VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolId;
use parts::{collect_expr_parts, has_http_scheme_prefix, UrlPart};
use rustc_hash::FxHashMap;

const MAX_CONST_DEPTH: usize = 8;
const SCHEME_PREFIX_CAP: usize = 8;

pub(super) struct GlobalFetchUrls {
    bindings: FxHashMap<SymbolId, Vec<UrlPart>>,
    global_fetch_reassigned: bool,
    global_this_reassigned: bool,
}

impl GlobalFetchUrls {
    pub(super) fn collect(program: &Program<'_>, scoping: &Scoping) -> Self {
        if has_unresolved_write(scoping, "fetch") {
            return Self {
                bindings: FxHashMap::default(),
                global_fetch_reassigned: true,
                global_this_reassigned: true,
            };
        }
        let mut collector = GlobalFetchCollector {
            scoping,
            in_const: false,
            bindings: FxHashMap::default(),
            global_fetch_reassigned: false,
        };
        collector.visit_program(program);
        Self {
            bindings: collector.bindings,
            global_fetch_reassigned: collector.global_fetch_reassigned,
            global_this_reassigned: has_unresolved_write(scoping, "globalThis"),
        }
    }

    pub(super) fn is_global_http_fetch(
        &self,
        call: &CallExpression<'_>,
        scoping: &Scoping,
    ) -> bool {
        if self.global_fetch_reassigned || !self.is_global_fetch_callee(&call.callee, scoping) {
            return false;
        }
        let Some(arg) = call.arguments.first().and_then(Argument::as_expression) else {
            return false;
        };
        let mut parts = Vec::new();
        collect_expr_parts(arg, &mut parts);
        let mut prefix = String::new();
        self.expand_prefix(&parts, scoping, 0, &mut prefix);
        has_http_scheme_prefix(&prefix)
    }

    fn is_global_fetch_callee(&self, callee: &Expression<'_>, scoping: &Scoping) -> bool {
        match callee.get_inner_expression() {
            Expression::Identifier(id) if id.name == "fetch" => is_unresolved(id, scoping),
            expr => {
                !self.global_this_reassigned
                    && expr.as_member_expression().is_some_and(|m| {
                        no_mistakes_core::ast::member_property_name(m).as_deref() == Some("fetch")
                            && is_unresolved_global(m.object(), "globalThis", scoping)
                    })
            }
        }
    }

    fn expand_prefix(
        &self,
        parts: &[UrlPart],
        scoping: &Scoping,
        depth: usize,
        out: &mut String,
    ) -> bool {
        if depth >= MAX_CONST_DEPTH {
            return false;
        }
        for part in parts {
            match part {
                UrlPart::Static(text) => {
                    out.push_str(text);
                    if out.len() >= SCHEME_PREFIX_CAP {
                        return false;
                    }
                }
                UrlPart::Ref(rid) => {
                    let Some(target) = scoping
                        .get_reference(*rid)
                        .symbol_id()
                        .and_then(|s| self.bindings.get(&s))
                    else {
                        return false;
                    };
                    if !self.expand_prefix(target, scoping, depth + 1, out) {
                        return false;
                    }
                }
                UrlPart::Dynamic => return false,
            }
        }
        true
    }
}

struct GlobalFetchCollector<'a> {
    scoping: &'a Scoping,
    in_const: bool,
    bindings: FxHashMap<SymbolId, Vec<UrlPart>>,
    global_fetch_reassigned: bool,
}

impl GlobalFetchCollector<'_> {
    fn check_global_fetch_write(&mut self, target: &SimpleAssignmentTarget<'_>) {
        let (object, is_fetch) = match target {
            SimpleAssignmentTarget::StaticMemberExpression(m) => {
                (&m.object, m.property.name == "fetch")
            }
            SimpleAssignmentTarget::ComputedMemberExpression(m) => (
                &m.object,
                no_mistakes_core::ast::computed_property_name(m).as_deref() == Some("fetch"),
            ),
            _ => return,
        };
        if is_fetch && is_unresolved_global(object, "globalThis", self.scoping) {
            self.global_fetch_reassigned = true;
        }
    }
}

impl<'a> Visit<'a> for GlobalFetchCollector<'a> {
    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        let prev = self.in_const;
        self.in_const = decl.kind == VariableDeclarationKind::Const;
        walk::walk_variable_declaration(self, decl);
        self.in_const = prev;
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if self.in_const {
            if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&decl.id, &decl.init) {
                if let Some(sym) = id.symbol_id.get().filter(|s| {
                    !self
                        .scoping
                        .get_resolved_reference_ids(*s)
                        .iter()
                        .any(|r| self.scoping.get_reference(*r).is_write())
                }) {
                    let mut parts = Vec::new();
                    collect_expr_parts(init, &mut parts);
                    if !matches!(parts.first(), Some(UrlPart::Dynamic)) {
                        self.bindings.insert(sym, parts);
                    }
                }
            }
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        if let Some(simple) = target.as_simple_assignment_target() {
            self.check_global_fetch_write(simple);
        }
        walk::walk_assignment_target(self, target);
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        self.check_global_fetch_write(target);
        walk::walk_simple_assignment_target(self, target);
    }
}

fn has_unresolved_write(scoping: &Scoping, name: &str) -> bool {
    scoping
        .root_unresolved_references()
        .get(name)
        .is_some_and(|refs| {
            refs.iter()
                .any(|rid| scoping.get_reference(*rid).is_write())
        })
}

fn is_unresolved(id: &IdentifierReference<'_>, scoping: &Scoping) -> bool {
    id.reference_id
        .get()
        .is_some_and(|rid| scoping.get_reference(rid).symbol_id().is_none())
}

fn is_unresolved_global(expr: &Expression<'_>, name: &str, scoping: &Scoping) -> bool {
    matches!(expr.get_inner_expression(), Expression::Identifier(id) if id.name == name && is_unresolved(id, scoping))
}
