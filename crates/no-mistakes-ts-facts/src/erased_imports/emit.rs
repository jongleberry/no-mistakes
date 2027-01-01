use serde_json::Value;
use std::sync::Arc;

/// Keep absence distinct from an explicit false across multiple bases.
#[derive(Clone, Debug, Default)]
pub struct EmitOptions {
    node_module_mode: Option<bool>,
    pub(super) verbatim: Option<bool>,
    configured: bool,
    missing_base: bool,
    // A present null resets an inherited mode, even in a later extends base.
    module: Option<Option<Arc<str>>>,
    resolution: Option<Option<Arc<str>>>,
    resolve_json: Option<Option<bool>>,
    strict: Option<bool>,
    strict_null_checks: Option<bool>,
    experimental: Option<bool>,
    metadata: Option<bool>,
    jsx: Option<Arc<str>>,
    factory: Option<Arc<str>>,
    fragment: Option<Arc<str>>,
}

impl EmitOptions {
    /// TypeScript recognizes JSX pragmas in leading block comments. Use the
    /// parser's spans so strings and comments after code cannot set the mode.
    pub(super) fn pragmas(program: &oxc_ast::ast::Program<'_>) -> Option<Box<Self>> {
        use oxc_span::GetSpan;
        let start = program
            .directives
            .first()
            .map(GetSpan::span)
            .or_else(|| program.body.first().map(GetSpan::span))?
            .start;
        let mut overrides = None;
        for comment in program.comments.iter().take_while(|c| c.span.end <= start) {
            if !comment.is_block() {
                continue;
            }
            let text = comment.content_span().source_text(program.source_text);
            let mut words = text.split_whitespace().filter(|w| *w != "*");
            while let Some(word) = words.next() {
                let key = word.trim_start_matches('*');
                if !matches!(key, "@jsx" | "@jsxFrag" | "@jsxRuntime") {
                    continue;
                }
                let Some(value) = words.next() else { break };
                let options = overrides.get_or_insert_with(Box::<Self>::default);
                match key {
                    "@jsx" => options.factory = Some(value.into()),
                    "@jsxFrag" => options.fragment = Some(value.into()),
                    _ if value == "classic" => options.jsx = Some("react".into()),
                    _ if value == "automatic" => options.jsx = Some("react-jsx".into()),
                    _ => {}
                }
            }
        }
        overrides
    }

    /// A missing or unreadable project keeps the query's unconfigured fallback.
    pub fn resolution_mode(&self) -> Option<&str> {
        (self.configured
            && crate::module_resolution::mode_is_known(
                self.missing_base,
                &self.module,
                &self.resolution,
            ))
        .then(|| {
            crate::module_resolution::effective_mode(
                self.module.as_ref().and_then(|module| module.as_deref()),
                self.resolution.as_ref().and_then(|value| value.as_deref()),
            )
        })
    }

    /// Earlier values cannot settle the mode across an unread extends entry.
    pub fn missing_base(&mut self) {
        self.missing_base = true;
        self.module = None;
        self.resolution = None;
        self.resolve_json = None;
    }

    pub fn overlay(&mut self, later: Self) {
        if later.missing_base {
            self.missing_base();
        }
        self.configured |= later.configured;
        self.node_module_mode = later.node_module_mode.or(self.node_module_mode);
        self.verbatim = later.verbatim.or(self.verbatim);
        self.module = later.module.or(self.module.take());
        self.resolution = later.resolution.or(self.resolution.take());
        self.resolve_json = later.resolve_json.or(self.resolve_json);
        self.strict = later.strict.or(self.strict);
        self.strict_null_checks = later.strict_null_checks.or(self.strict_null_checks);
        self.experimental = later.experimental.or(self.experimental);
        self.metadata = later.metadata.or(self.metadata);
        self.jsx = later.jsx.or(self.jsx.take());
        self.factory = later.factory.or(self.factory.take());
        self.fragment = later.fragment.or(self.fragment.take());
    }

    pub fn read(&mut self, config: &Value) {
        let options = config.get("compilerOptions").unwrap_or(&Value::Null);
        let string = |key: &str| options.get(key).and_then(Value::as_str).map(Arc::from);
        let flag = |key: &str| options.get(key).and_then(Value::as_bool);
        self.overlay(Self {
            node_module_mode: options.get("module").map(|module| {
                module.as_str().is_some_and(|value| {
                    value.eq_ignore_ascii_case("node16") || value.eq_ignore_ascii_case("nodenext")
                })
            }),
            verbatim: flag("verbatimModuleSyntax"),
            configured: true,
            missing_base: false,
            module: options
                .get("module")
                .map(|value| value.as_str().map(Arc::from)),
            resolution: options
                .get("moduleResolution")
                .map(|value| value.as_str().map(Arc::from)),
            resolve_json: options.get("resolveJsonModule").map(Value::as_bool),
            strict: flag("strict"),
            strict_null_checks: flag("strictNullChecks"),
            experimental: flag("experimentalDecorators"),
            metadata: flag("emitDecoratorMetadata"),
            jsx: string("jsx"),
            factory: string("jsxFactory").or_else(|| string("reactNamespace")),
            fragment: string("jsxFragmentFactory"),
        });
    }

    /// Whether the importer format determines the emitted static load.
    pub fn node_module_mode(&self) -> bool {
        self.node_module_mode.unwrap_or(false)
    }

    /// Whether TypeScript resolves JSON modules for this tsconfig.
    pub fn resolves_json(&self) -> bool {
        let module = self.module.as_ref().and_then(|value| value.as_deref());
        self.resolve_json.flatten().unwrap_or_else(|| {
            module.is_some_and(|m| {
                m.eq_ignore_ascii_case("node20") || m.eq_ignore_ascii_case("nodenext")
            }) || self.resolution_mode() == Some("bundler")
        })
    }

    pub(super) fn strict_null_checks(&self) -> bool {
        // TypeScript 6 defaults strict to true.
        self.strict_null_checks.or(self.strict).unwrap_or(true)
    }

    pub(super) fn metadata(&self) -> bool {
        self.experimental == Some(true) && self.metadata == Some(true)
    }

    pub(super) fn factory_uses(&self, name: &str, fragment: bool) -> bool {
        if self.jsx.as_deref().is_some_and(|mode| {
            ["react-jsx", "react-jsxdev"]
                .iter()
                .any(|automatic| mode.eq_ignore_ascii_case(automatic))
        }) {
            return false;
        }
        let matches = |factory: &str| factory.split('.').next() == Some(name);
        matches(self.factory.as_deref().unwrap_or("React"))
            || (fragment && self.fragment.as_deref().is_some_and(matches))
    }
}
