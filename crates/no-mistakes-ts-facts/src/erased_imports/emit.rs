use serde_json::Value;
use std::sync::Arc;

/// Keep absence distinct from an explicit false across multiple bases.
#[derive(Clone, Debug, Default)]
pub struct EmitOptions {
    pub(super) verbatim: Option<bool>,
    experimental: Option<bool>,
    metadata: Option<bool>,
    jsx: Option<Arc<str>>,
    factory: Option<Arc<str>>,
    fragment: Option<Arc<str>>,
}

impl EmitOptions {
    pub fn overlay(&mut self, later: Self) {
        self.verbatim = later.verbatim.or(self.verbatim);
        self.experimental = later.experimental.or(self.experimental);
        self.metadata = later.metadata.or(self.metadata);
        self.jsx = later.jsx.or(self.jsx.take());
        self.factory = later.factory.or(self.factory.take());
        self.fragment = later.fragment.or(self.fragment.take());
    }

    pub fn read(&mut self, config: &Value) {
        let Some(options) = config.get("compilerOptions") else {
            return;
        };
        let string = |key: &str| options.get(key).and_then(Value::as_str).map(Arc::from);
        let flag = |key: &str| options.get(key).and_then(Value::as_bool);
        self.overlay(Self {
            verbatim: flag("verbatimModuleSyntax"),
            experimental: flag("experimentalDecorators"),
            metadata: flag("emitDecoratorMetadata"),
            jsx: string("jsx"),
            factory: string("jsxFactory").or_else(|| string("reactNamespace")),
            fragment: string("jsxFragmentFactory"),
        });
    }

    pub(super) fn metadata(&self) -> bool {
        self.experimental == Some(true) && self.metadata == Some(true)
    }

    pub(super) fn factory_uses(&self, name: &str, fragment: bool) -> bool {
        if self
            .jsx
            .as_deref()
            .is_some_and(|mode| !mode.eq_ignore_ascii_case("react"))
        {
            return false;
        }
        let matches = |factory: &str| factory.split('.').next() == Some(name);
        matches(self.factory.as_deref().unwrap_or("React"))
            || (fragment && self.fragment.as_deref().is_some_and(matches))
    }
}
