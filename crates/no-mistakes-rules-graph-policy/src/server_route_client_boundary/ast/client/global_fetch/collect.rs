use super::parts::{collect_url_arg, is_unresolved_global, UrlArg};
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Expression, Program, SimpleAssignmentTarget,
    VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolId;
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) struct CollectedGlobals {
    pub(super) bindings: FxHashMap<SymbolId, UrlArg>,
    pub(super) global_fetch_reassigned: bool,
    pub(super) global_this_reassigned: bool,
    pub(super) global_url_reassigned: bool,
    pub(super) global_request_reassigned: bool,
}

pub(super) fn collect_globals(program: &Program<'_>, scoping: &Scoping) -> CollectedGlobals {
    if has_unresolved_write(scoping, "fetch") {
        return CollectedGlobals {
            bindings: FxHashMap::default(),
            global_fetch_reassigned: true,
            global_this_reassigned: true,
            global_url_reassigned: true,
            global_request_reassigned: true,
        };
    }
    let mut collector = GlobalFetchCollector {
        scoping,
        in_const: false,
        bindings: FxHashMap::default(),
        mutated_url_symbols: FxHashSet::default(),
        global_fetch_reassigned: false,
        global_url_reassigned: has_unresolved_write(scoping, "URL"),
        global_request_reassigned: has_unresolved_write(scoping, "Request"),
    };
    collector.visit_program(program);
    for sym in collector.mutated_url_symbols {
        collector.bindings.remove(&sym);
    }
    CollectedGlobals {
        bindings: collector.bindings,
        global_fetch_reassigned: collector.global_fetch_reassigned,
        global_this_reassigned: has_unresolved_write(scoping, "globalThis"),
        global_url_reassigned: collector.global_url_reassigned,
        global_request_reassigned: collector.global_request_reassigned,
    }
}

struct GlobalFetchCollector<'a> {
    scoping: &'a Scoping,
    in_const: bool,
    bindings: FxHashMap<SymbolId, UrlArg>,
    mutated_url_symbols: FxHashSet<SymbolId>,
    global_fetch_reassigned: bool,
    global_url_reassigned: bool,
    global_request_reassigned: bool,
}

impl GlobalFetchCollector<'_> {
    fn check_global_write(&mut self, target: &SimpleAssignmentTarget<'_>) {
        let (object, prop) = match target {
            SimpleAssignmentTarget::StaticMemberExpression(m) => (
                &m.object,
                Some(std::borrow::Cow::Borrowed(m.property.name.as_str())),
            ),
            SimpleAssignmentTarget::ComputedMemberExpression(m) => {
                (&m.object, no_mistakes_core::ast::computed_property_name(m))
            }
            _ => return,
        };
        let Some(prop) = prop.as_deref() else {
            return;
        };
        if is_unresolved_global(object, "globalThis", self.scoping) {
            match prop {
                "fetch" => self.global_fetch_reassigned = true,
                "URL" => self.global_url_reassigned = true,
                "Request" => self.global_request_reassigned = true,
                _ => {}
            }
        } else if matches!(prop, "href" | "protocol") {
            if let Expression::Identifier(id) = object.get_inner_expression() {
                if let Some(sym) = id
                    .reference_id
                    .get()
                    .and_then(|rid| self.scoping.get_reference(rid).symbol_id())
                {
                    self.mutated_url_symbols.insert(sym);
                }
            }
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
                    if let Some(url_arg) = collect_url_arg(init, self.scoping) {
                        self.bindings.insert(sym, url_arg);
                    }
                }
            }
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        if let Some(simple) = target.as_simple_assignment_target() {
            self.check_global_write(simple);
        }
        walk::walk_assignment_target(self, target);
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        self.check_global_write(target);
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
