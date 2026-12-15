// Object literal offsets identify allocations. Resolve references when the
// initializer is visited so a later shadow cannot change their identity.
#[derive(Default)]
struct ChunkSettings {
    roots: FxHashMap<usize, FxHashMap<String, u32>>,
    properties: FxHashMap<u32, FxHashMap<String, u32>>,
}

impl ImportCollector {
    fn record_chunk_settings(&mut self, name: Option<&str>, init: Option<&Expression<'_>>) {
        if !self.collect_query_chunk_proofs {
            return;
        }
        if let (Some(name), Some(init)) = (name, init) {
            if let Some(origin) = self.chunk_setting_origin(init) {
                let scope = self.current_lexical_scope_id();
                self.bounded_domains
                    .sources
                    .settings
                    .roots
                    .entry(scope)
                    .or_default()
                    .insert(name.to_string(), origin);
            }
        }
    }

    fn chunk_setting_origin(&mut self, value: &Expression<'_>) -> Option<u32> {
        let Expression::ObjectExpression(object) = value.get_inner_expression() else {
            let path = stable_operand_name(value)?;
            return self
                .setting_path(&path)
                .filter(|(_, rest)| rest.is_empty())
                .map(|(origin, _)| origin);
        };
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                continue;
            };
            if let (Some(key), Some(origin)) = (
                property
                    .key
                    .static_name()
                    .and_then(|key| key.as_str().map(chunk_key)),
                self.chunk_setting_origin(&property.value),
            ) {
                self.bounded_domains
                    .sources
                    .settings
                    .properties
                    .entry(object.span.start)
                    .or_default()
                    .insert(key, origin);
            }
        }
        Some(object.span.start)
    }

    fn setting_path<'a>(&self, path: &'a str) -> Option<(u32, &'a str)> {
        let settings = &self.bounded_domains.sources.settings;
        let scope = self.callee_binding_scope(path)?;
        let (root, mut rest) = path.split_once('.').unwrap_or((path, ""));
        let mut origin = *settings.roots.get(&scope)?.get(root)?;
        while !rest.is_empty() {
            let (key, tail) = rest.split_once('.').unwrap_or((rest, ""));
            let Some(next) = settings
                .properties
                .get(&origin)
                .and_then(|keys| keys.get(key))
            else {
                break;
            };
            origin = *next;
            rest = tail;
        }
        Some((origin, rest))
    }

    fn shared_chunk_parent(&self, parent: &str, escaped: &str) -> bool {
        let Some((expected, suffix)) = self.setting_path(parent) else {
            return false;
        };
        let Some((actual, path)) = self.setting_path(escaped) else {
            return false;
        };
        expected == actual && (path.is_empty() || path == suffix)
    }
}
