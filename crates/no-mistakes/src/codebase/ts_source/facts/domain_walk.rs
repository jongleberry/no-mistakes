use super::{CallOwnerFact, TsFactPlan};
use crate::codebase::ts_http_calls::{
    export_default_allows_http, record_http_call_with_env, HttpCall,
};
use crate::codebase::ts_source::facts::call_sites::{CallSiteContext, CallSiteFact};
use crate::codebase::ts_trpc::{finish_trpc_calls, scoped_procedure_path_from_call, TrpcCallFact};
use no_mistakes_ts_analysis::fetch_method::FetchMethodEnv;
use oxc_ast::ast::{
    ArrowFunctionExpression, CallExpression, ExportDefaultDeclaration, Function, NewExpression,
    Program,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

#[derive(Default)]
pub(super) struct FusedDomainCalls {
    pub http_calls: Vec<HttpCall>,
    pub trpc_calls: Vec<TrpcCallFact>,
    pub call_sites: Vec<CallSiteFact>,
    pub(crate) constructors: Vec<CallSiteFact>,
    pub call_owners: Vec<CallOwnerFact>,
}

pub(super) fn collect_fused_domain_calls<'a>(
    program: &'a Program<'a>,
    source: &'a str,
    plan: TsFactPlan,
    http_prefixes: &[&str],
    semantic: Option<&oxc_semantic::Semantic<'a>>,
    fetch_env: &FetchMethodEnv<'a, 'a>,
) -> FusedDomainCalls {
    if !plan.http_calls && !plan.trpc_calls && !plan.call_sites {
        return FusedDomainCalls::default();
    }
    let mut visitor = DomainCallVisitor {
        source,
        http_prefixes,
        fetch_env,
        http_ok: plan.http_calls,
        collect_http: plan.http_calls,
        semantic,
        sites: CallSiteContext::new(source, semantic),
        collect_trpc: plan.trpc_calls,
        collect_call_sites: plan.call_sites,
        call_site_scope: Vec::new(),
        hits: FusedDomainCalls::default(),
    };
    visitor.visit_program(program);
    crate::diagnostics::record_ast_walk();
    finish_trpc_calls(&mut visitor.hits.trpc_calls);
    visitor.hits
}

struct DomainCallVisitor<'a, 'b> {
    source: &'a str,
    semantic: Option<&'b oxc_semantic::Semantic<'a>>,
    sites: CallSiteContext<'a, 'b>,
    http_prefixes: &'b [&'a str],
    fetch_env: &'b FetchMethodEnv<'a, 'a>,
    http_ok: bool,
    collect_http: bool,
    collect_trpc: bool,
    collect_call_sites: bool,
    call_site_scope: Vec<Option<(&'a str, u32)>>,
    hits: FusedDomainCalls,
}

impl<'a> DomainCallVisitor<'a, '_> {
    fn record_call(&mut self, call: &CallExpression<'a>) {
        if self.collect_http && self.http_ok {
            record_http_call_with_env(
                call,
                self.source,
                self.http_prefixes,
                self.fetch_env,
                &mut self.hits.http_calls,
            );
        }
        if self.collect_trpc {
            if let Some(path) =
                scoped_procedure_path_from_call(call, self.semantic.map(|s| s.scoping()))
            {
                self.hits.trpc_calls.push(path);
            }
        }
        if self.collect_call_sites {
            let nearest = self.call_site_scope.iter().rev().flatten().next().copied();
            self.sites.record(
                nearest.map(|(name, _)| name),
                &call.callee,
                &call.arguments,
                call.span,
                call.optional,
                &mut self.hits.call_sites,
            );
            if let Some((caller, caller_offset)) = nearest {
                self.hits.call_owners.push(CallOwnerFact {
                    call_offset: call.span.start,
                    caller: caller.to_string(),
                    caller_offset,
                    direct: self.call_site_scope.last().copied().flatten().is_some(),
                });
            }
        }
    }
}

impl<'a> Visit<'a> for DomainCallVisitor<'a, '_> {
    fn visit_new_expression(&mut self, new: &NewExpression<'a>) {
        if self.collect_call_sites {
            // Keep construction separate from ordinary calls used by domain checks.
            let nearest = self.call_site_scope.iter().rev().flatten().next().copied();
            self.sites.record(
                nearest.map(|(name, _)| name),
                &new.callee,
                &new.arguments,
                new.span,
                false,
                &mut self.hits.constructors,
            );
        }
        walk::walk_new_expression(self, new);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.record_call(call);
        walk::walk_call_expression(self, call);
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        let entry = function
            .id
            .as_ref()
            .map(|id| (id.name.as_str(), function.span.start));
        if self.collect_call_sites {
            self.call_site_scope.push(entry);
        }
        walk::walk_function(self, function, flags);
        if self.collect_call_sites {
            self.call_site_scope.pop();
        }
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        if self.collect_call_sites {
            self.call_site_scope.push(None);
        }
        walk::walk_arrow_function_expression(self, arrow);
        if self.collect_call_sites {
            self.call_site_scope.pop();
        }
    }

    fn visit_export_default_declaration(&mut self, decl: &ExportDefaultDeclaration<'a>) {
        let previous = self.http_ok;
        if self.collect_http && !export_default_allows_http(decl) {
            self.http_ok = false;
        }
        walk::walk_export_default_declaration(self, decl);
        self.http_ok = previous;
    }
}
