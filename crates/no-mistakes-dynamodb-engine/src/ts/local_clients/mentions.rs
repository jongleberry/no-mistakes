use crate::ts::imports::TsDynamoImports;
use oxc_ast::ast::{Expression, IdentifierReference, Statement, TSType};
use oxc_ast_visit::Visit;
use rustc_hash::FxHashMap;

#[derive(Clone, Debug, Default)]
pub(super) struct MentionSet {
    pub(super) direct: bool,
    pub(super) bids: Vec<u32>,
}

impl MentionSet {
    pub(super) fn merge(&mut self, other: MentionSet) {
        self.direct |= other.direct;
        for bid in other.bids {
            if !self.bids.contains(&bid) {
                self.bids.push(bid);
            }
        }
    }
}

pub(super) fn collect_expr_mentions(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
) -> MentionSet {
    let mut finder = MentionCollector {
        imports,
        bindings,
        out: MentionSet::default(),
    };
    finder.visit_expression(expr);
    finder.out
}

pub(super) fn collect_stmt_mentions(
    stmt: &Statement<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
) -> MentionSet {
    let mut finder = MentionCollector {
        imports,
        bindings,
        out: MentionSet::default(),
    };
    finder.visit_statement(stmt);
    finder.out
}

struct MentionCollector<'a> {
    imports: &'a TsDynamoImports,
    bindings: &'a FxHashMap<u32, u32>,
    out: MentionSet,
}

impl<'a> Visit<'a> for MentionCollector<'_> {
    fn visit_ts_type(&mut self, _: &TSType<'a>) {}

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if self.imports.custom_wrappers.contains(id.name.as_str()) {
            self.out.direct = true;
            return;
        }
        let Some(&bid) = self.bindings.get(&id.span.start) else {
            return;
        };
        if self.imports.sdk_client_bindings.contains(&bid)
            || self.imports.sdk_namespace_bindings.contains(&bid)
        {
            self.out.direct = true;
        } else if !self.out.bids.contains(&bid) {
            self.out.bids.push(bid);
        }
    }
}
