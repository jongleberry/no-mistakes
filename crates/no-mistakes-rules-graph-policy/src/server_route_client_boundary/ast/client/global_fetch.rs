mod collect;
mod parts;

use collect::collect_globals;
use oxc_ast::ast::{Argument, CallExpression, Expression, Program};
use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolId;
use parts::{
    collect_url_arg, has_http_scheme_prefix, is_guaranteed_relative_url, is_unresolved,
    is_unresolved_global, UrlArg, UrlPart,
};
use rustc_hash::FxHashMap;

const MAX_CONST_DEPTH: usize = 8;
const SCHEME_PREFIX_CAP: usize = 64;

pub(super) struct GlobalFetchUrls {
    bindings: FxHashMap<SymbolId, UrlArg>,
    global_fetch_reassigned: bool,
    global_this_reassigned: bool,
    global_url_reassigned: bool,
    global_request_reassigned: bool,
}

impl GlobalFetchUrls {
    pub(super) fn collect(program: &Program<'_>, scoping: &Scoping) -> Self {
        let collected = collect_globals(program, scoping);
        Self {
            bindings: collected.bindings,
            global_fetch_reassigned: collected.global_fetch_reassigned,
            global_this_reassigned: collected.global_this_reassigned,
            global_url_reassigned: collected.global_url_reassigned,
            global_request_reassigned: collected.global_request_reassigned,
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
        let Some(url_arg) = collect_url_arg(arg, scoping) else {
            return false;
        };
        self.is_http_url_arg(&url_arg, scoping, 0, true)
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

    fn is_http_url_arg(
        &self,
        arg: &UrlArg,
        scoping: &Scoping,
        depth: usize,
        allow_request: bool,
    ) -> bool {
        if depth >= MAX_CONST_DEPTH {
            return false;
        }
        match arg {
            UrlArg::Parts(parts) => self.is_http_parts(parts, scoping, depth, allow_request),
            UrlArg::UrlCtor {
                via_global_this,
                input,
                base,
            } => {
                if self.global_url_reassigned || (*via_global_this && self.global_this_reassigned) {
                    return false;
                }
                if self.is_http_url_arg(input, scoping, depth + 1, false) {
                    return true;
                }
                base.as_deref().is_some_and(|base| {
                    self.is_guaranteed_relative_arg(input, scoping, depth + 1)
                        && self.is_http_url_arg(base, scoping, depth + 1, false)
                })
            }
            UrlArg::RequestCtor {
                via_global_this,
                input,
            } => {
                allow_request
                    && !self.global_request_reassigned
                    && !(*via_global_this && self.global_this_reassigned)
                    && self.is_http_url_arg(input, scoping, depth + 1, true)
            }
        }
    }

    fn is_http_parts(
        &self,
        parts: &[UrlPart],
        scoping: &Scoping,
        depth: usize,
        allow_request: bool,
    ) -> bool {
        if let [UrlPart::Ref(rid)] = parts {
            return scoping
                .get_reference(*rid)
                .symbol_id()
                .and_then(|s| self.bindings.get(&s))
                .is_some_and(|target| {
                    self.is_http_url_arg(target, scoping, depth + 1, allow_request)
                });
        }
        let mut prefix = String::new();
        self.expand_prefix(parts, scoping, depth, &mut prefix);
        has_http_scheme_prefix(&prefix)
    }

    fn is_guaranteed_relative_arg(&self, arg: &UrlArg, scoping: &Scoping, depth: usize) -> bool {
        if depth >= MAX_CONST_DEPTH {
            return false;
        }
        let UrlArg::Parts(parts) = arg else {
            return false;
        };
        if let [UrlPart::Ref(rid)] = parts.as_slice() {
            return scoping
                .get_reference(*rid)
                .symbol_id()
                .and_then(|s| self.bindings.get(&s))
                .is_some_and(|target| self.is_guaranteed_relative_arg(target, scoping, depth + 1));
        }
        let mut prefix = String::new();
        let is_complete = self.expand_prefix(parts, scoping, depth, &mut prefix);
        is_guaranteed_relative_url(&prefix, is_complete)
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
            if out.len() >= SCHEME_PREFIX_CAP {
                return false;
            }
            match part {
                UrlPart::Static(text) => out.push_str(text),
                UrlPart::Ref(rid) => {
                    let Some(UrlArg::Parts(target)) = scoping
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
