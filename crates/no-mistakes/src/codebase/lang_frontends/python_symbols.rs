use ruff_python_ast::visitor::{walk_expr, walk_stmt, Visitor};
use ruff_python_ast::{Expr, Stmt, StmtClassDef, StmtFunctionDef};
use ruff_text_size::Ranged;
use std::collections::{BTreeMap, BTreeSet};

use super::python_symbol_types::{
    PythonBinding, PythonClass, PythonMemberCall, PythonSymbols, PythonTypeRef,
};

#[derive(Clone)]
struct Write {
    owner: Option<PythonTypeRef>,
    constructor: PythonBinding,
}

#[derive(Default)]
struct Scope {
    writes: BTreeMap<String, Vec<Write>>,
    class: bool,
    wildcard: bool,
}

struct Reader<'a> {
    symbols: PythonSymbols,
    scopes: Vec<Scope>,
    classes: Vec<String>,
    definition_path: Vec<String>,
    nonlocal_names: BTreeSet<String>,
    prepare: bool,
    relative_modules: BTreeMap<u32, String>,
    newlines: &'a [usize],
}

include!("python_symbols_binding.rs");
include!("python_symbols_scan.rs");
include!("python_symbols_comprehension.rs");
include!("python_symbols_definitions.rs");
include!("python_symbols_members.rs");
include!("python_symbols_constructors.rs");

impl Reader<'_> {
    fn line(&self, offset: u32) -> u32 {
        (self.newlines.partition_point(|end| *end < offset as usize) + 1) as u32
    }

    fn receiver_type(&self, expr: &Expr, offset: u32) -> Option<PythonTypeRef> {
        match expr {
            Expr::Name(name) => self.lookup(name.id.as_str(), offset),
            Expr::Call(call) => self.constructor_type(call),
            _ => None,
        }
    }

    fn call(&mut self, call: &ruff_python_ast::ExprCall) {
        let Expr::Attribute(attr) = call.func.as_ref() else {
            return;
        };
        if self.prepare {
            return;
        }
        let offset = call.start().to_u32();
        self.symbols.member_calls.push(PythonMemberCall {
            member: attr.attr.to_string(),
            line: self.line(offset),
            owner: self.receiver_type(&attr.value, offset),
            self_receiver: matches!(
                attr.value.as_ref(),
                Expr::Name(name) if name.id.as_str() == "self"
            ),
        });
    }
}

include!("python_symbols_visitor.rs");

pub(crate) fn read(
    tree: &ruff_python_ast::ModModule,
    source: &str,
    relative_modules: Option<&BTreeMap<u32, String>>,
) -> PythonSymbols {
    let newlines: Vec<_> = source.match_indices('\n').map(|(at, _)| at).collect();
    let mut reader = Reader {
        symbols: PythonSymbols::default(),
        scopes: vec![Scope::default()],
        classes: Vec::new(),
        definition_path: Vec::new(),
        nonlocal_names: BTreeSet::new(),
        prepare: false,
        relative_modules: relative_modules.cloned().unwrap_or_default(),
        newlines: &newlines,
    };
    let scan = BindingScan::read(tree);
    for name in scan.globals {
        reader.bind_root(&name, None, 0);
    }
    reader.nonlocal_names = scan.nonlocals;
    reader.prepare = true;
    reader.visit_body(&tree.body);
    reader.prepare = false;
    reader.visit_body(&tree.body);
    reader
        .symbols
        .member_calls
        .sort_by(|left, right| (left.line, &left.member).cmp(&(right.line, &right.member)));
    reader.symbols.module_bindings = reader.scopes[0]
        .writes
        .iter()
        .map(|(name, writes)| {
            (
                name.clone(),
                writes
                    .iter()
                    .map(|write| write.constructor.clone())
                    .chain(reader.scopes[0].wildcard.then_some(PythonBinding::Invalid))
                    .collect(),
            )
        })
        .collect();
    reader.symbols
}
