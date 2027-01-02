use crate::fetch::helper_url::ConstUrlExpr;
use crate::fetch::types::{CacheKind, FetchOccurrence, SkippedHttpHelperCall};
use oxc_span::Span;
use oxc_syntax::reference::ReferenceId;
use oxc_syntax::symbol::SymbolId;
use std::collections::HashSet;

pub struct FetchVisitor<'a> {
    pub source: &'a str,
    pub file: String,
    pub fetches: Vec<FetchOccurrence>,
    pub is_client: bool,
    pub is_route_handler: bool,
    pub cached_function: Option<String>,
    pub cached_kind: Option<CacheKind>,
    pub fetch_scope_stack: Vec<FetchScope>,
    pub in_var_declaration: bool,
    pub component_span: Option<Span>,
    pub function_name_stack: Vec<Option<String>>,
    pub conditional_depth: u32,
    pub promise_all_depth: u32,
    pub try_depth: u32,
    pub pending_var_name: Option<String>,
    pub fetch_spans: Vec<Span>,
    pub helpers_only: bool,
    pub skipped_helpers: Vec<SkippedHttpHelperCall>,
    /// Outermost named top-level function (name and binding) enclosing the
    /// visit position, when its binding is statically known.
    pub outer_function: Option<(String, SymbolId)>,
    /// One entry per `fetches` item: the `outer_function` at that call.
    pub fetch_outer_functions: Vec<Option<(String, SymbolId)>>,
    pub(crate) pending_var_symbol: Option<SymbolId>,
    /// Same-file functions that return their argument, or return a function
    /// which calls or returns it, plus React `cache` and `unstable_cache`. Filled only
    /// when `helpers_only` is set.
    pub(crate) deferring_names: rustc_hash::FxHashSet<String>,
    /// Default or namespace import of `react`, so `React.cache` can name an export.
    pub(crate) react_cache_objects: rustc_hash::FxHashSet<String>,
    pub(crate) helper_references:
        rustc_hash::FxHashMap<ReferenceId, Vec<crate::fetch::helpers::HttpClientHelper>>,
    pub(crate) const_url_bindings: rustc_hash::FxHashMap<SymbolId, ConstUrlExpr>,
    pub(crate) const_url_references: rustc_hash::FxHashMap<ReferenceId, SymbolId>,
    pub(crate) fetch_env: crate::fetch_method::FetchMethodEnv<'static, 'static>,
    pub(crate) fetch_env_initialized: bool,
}

#[derive(Default)]
pub struct FetchScope {
    pub shadowed_identifiers: HashSet<String>,
    pub tracks_var_bindings: bool,
}

impl<'a> FetchVisitor<'a> {
    pub fn new(source: &'a str, file: &str, is_client: bool, is_route_handler: bool) -> Self {
        Self {
            source,
            file: file.to_string(),
            fetches: Vec::new(),
            is_client,
            is_route_handler,
            cached_function: None,
            cached_kind: None,
            fetch_scope_stack: vec![FetchScope {
                shadowed_identifiers: HashSet::new(),
                tracks_var_bindings: true,
            }],
            in_var_declaration: false,
            component_span: None,
            function_name_stack: Vec::new(),
            conditional_depth: 0,
            promise_all_depth: 0,
            try_depth: 0,
            pending_var_name: None,
            fetch_spans: Vec::new(),
            helpers_only: false,
            skipped_helpers: Vec::new(),
            outer_function: None,
            fetch_outer_functions: Vec::new(),
            pending_var_symbol: None,
            deferring_names: rustc_hash::FxHashSet::default(),
            react_cache_objects: rustc_hash::FxHashSet::default(),
            helper_references: rustc_hash::FxHashMap::default(),
            const_url_bindings: rustc_hash::FxHashMap::default(),
            const_url_references: rustc_hash::FxHashMap::default(),
            fetch_env: crate::fetch_method::FetchMethodEnv::empty(),
            fetch_env_initialized: false,
        }
    }

    pub fn has_helper_references(&self) -> bool {
        !self.helper_references.is_empty()
    }

    pub(super) fn enter_function(&mut self, name: Option<&str>, owner: Option<(&str, SymbolId)>) {
        if self.function_name_stack.is_empty() {
            self.outer_function = owner.map(|(binding, symbol)| (binding.to_owned(), symbol));
        }
        self.function_name_stack.push(name.map(str::to_owned));
    }

    pub fn leave_function(&mut self) {
        self.function_name_stack.pop();
        if self.function_name_stack.is_empty() {
            self.outer_function = None;
        }
    }

    pub fn current_function_name(&self) -> Option<String> {
        self.function_name_stack
            .iter()
            .rev()
            .find_map(|n| n.clone())
    }

    pub fn enter_fetch_scope(&mut self, tracks_var_bindings: bool) {
        self.fetch_scope_stack.push(FetchScope {
            shadowed_identifiers: HashSet::new(),
            tracks_var_bindings,
        });
    }

    pub fn leave_fetch_scope(&mut self) {
        self.fetch_scope_stack.pop();
    }

    pub fn mark_fetch_shadowed(&mut self) {
        if let Some(scope) = self.fetch_scope_stack.last_mut() {
            scope.shadowed_identifiers.insert("fetch".to_string());
        }
    }

    #[inline(never)]
    pub fn mark_identifier_shadowed_in_var_scope(&mut self, name: &str) {
        for scope in self.fetch_scope_stack.iter_mut().rev() {
            if scope.tracks_var_bindings {
                scope.shadowed_identifiers.insert(name.to_string());
                return;
            }
        }

        if let Some(scope) = self.fetch_scope_stack.last_mut() {
            scope.shadowed_identifiers.insert(name.to_string());
        }
    }

    pub fn mark_identifier_shadowed(&mut self, name: &str) {
        if let Some(scope) = self.fetch_scope_stack.last_mut() {
            scope.shadowed_identifiers.insert(name.to_string());
        }
    }

    pub fn is_fetch_shadowed(&self) -> bool {
        self.fetch_scope_stack
            .iter()
            .any(|scope| scope.shadowed_identifiers.contains("fetch"))
    }
}
