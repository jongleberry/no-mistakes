use super::bindings::Binding;
use super::ResourceFacts;
use no_mistakes_ts_facts::extract::CallableId;
use std::collections::HashMap;

pub(super) struct ResourceVisitor<'a> {
    pub(super) source: &'a str,
    /// Each lexical scope maps a local name to either a supported resource
    /// binding or a deliberate shadow. Keeping shadows beside bindings avoids
    /// treating a parameter, local, or reassignment as the imported API.
    pub(super) bindings: Vec<HashMap<String, Option<Binding>>>,
    pub(super) function_stack: Vec<String>,
    pub(super) function_id_stack: Vec<CallableId>,
    /// Indexes in `bindings` that correspond to function scopes. `var` lives
    /// in the closest of these, whereas `let` and `const` live in the current
    /// lexical scope.
    pub(super) function_binding_scopes: Vec<usize>,
    /// Structural names for top-level object/class aggregates. These qualify
    /// callable members without making eager property initializers look like
    /// deferred function bodies.
    pub(super) aggregate_stack: Vec<String>,
    /// The callable identity that owns a class aggregate. Object aggregates
    /// deliberately have no owner identity because their initializers are
    /// evaluated eagerly rather than through a class callable wrapper.
    pub(super) aggregate_id_stack: Vec<Option<CallableId>>,
    pub(super) anonymous_scopes: usize,
    /// Successful read spans in active calls. A loader array can have mixed results.
    pub(super) read_arguments: Vec<oxc_span::Span>,
    /// Start of the URL that the last worker constructor takes as its script.
    pub(super) worker_url: Option<u32>,
    pub(super) facts: ResourceFacts,
    pub(super) has_fs_import: bool,
    pub(super) file_literals: Vec<String>,
    pub(super) file_bases: Vec<String>,
    pub(super) file_helpers: HashMap<u32, super::visitor_file_helpers::FileHelper>,
    pub(super) script_paths: Vec<String>,
    pub(super) html: HashMap<String, String>,
    pub(super) mock_candidate: bool,
}

impl Default for ResourceVisitor<'_> {
    fn default() -> Self {
        Self {
            source: "",
            bindings: vec![HashMap::new()],
            function_stack: Vec::new(),
            function_id_stack: Vec::new(),
            function_binding_scopes: Vec::new(),
            aggregate_stack: Vec::new(),
            aggregate_id_stack: Vec::new(),
            anonymous_scopes: 0,
            read_arguments: Vec::new(),
            worker_url: None,
            facts: ResourceFacts::default(),
            has_fs_import: false,
            file_literals: Vec::new(),
            file_bases: Vec::new(),
            file_helpers: HashMap::new(),
            script_paths: Vec::new(),
            html: HashMap::new(),
            mock_candidate: false,
        }
    }
}
