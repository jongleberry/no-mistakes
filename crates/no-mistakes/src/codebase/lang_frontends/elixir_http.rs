#[path = "elixir_http_resources.rs"]
mod resources;

pub(super) fn routes_and_clients(
    source: &str,
    skip_routes: bool,
) -> (Vec<(String, String)>, Vec<String>) {
    let routes = if skip_routes {
        Vec::new()
    } else {
        extract_http_routes(source)
    };
    (routes, super::super::http_clients::extract_elixir(source))
}

pub(super) fn extract_http_routes(source: &str) -> Vec<(String, String)> {
    let source = super::super::strip::mask_triple_quoted_strings(source);
    let mut state = ExtractState::default();
    for line in source.lines() {
        state.process_line(line);
    }
    state.routes.sort();
    state.routes.dedup();
    state.routes
}

enum Statement {
    Scope(Option<String>, bool),
    Resources(Vec<(String, String)>),
    ResourcesBlock,
    MultilineResources(resources::PendingResources),
    Verb(String, String),
}

#[derive(Default)]
struct ExtractState {
    prefixes: Vec<(usize, Option<String>)>,
    routes: Vec<(String, String)>,
    opaque_rest: bool,
    pending_resources: Option<resources::PendingResources>,
}

impl ExtractState {
    fn process_line(&mut self, line: &str) {
        let indent = line.len() - line.trim_start().len();
        let trimmed = line.trim();
        if self.opaque_rest || trimmed.is_empty() || trimmed.starts_with('#') {
            return;
        }
        if let Some(pending) = self.pending_resources {
            self.advance_pending(pending, trimmed);
            return;
        }
        if is_end_line(trimmed) {
            while self
                .prefixes
                .last()
                .is_some_and(|(open, _)| *open >= indent)
            {
                self.prefixes.pop();
            }
            return;
        }
        self.dispatch_statement(trimmed, indent);
    }

    fn advance_pending(&mut self, pending: resources::PendingResources, trimmed: &str) {
        let code = resources::code_without_comment(trimmed);
        match resources::advance_multiline(pending, code) {
            resources::PendingStep::Continue(next) => self.pending_resources = Some(next),
            resources::PendingStep::OpenedBlock(open_indent) => {
                self.pending_resources = None;
                self.prefixes.push((open_indent, None));
            }
            resources::PendingStep::ClosedWithoutBlock => self.pending_resources = None,
        }
    }

    fn dispatch_statement(&mut self, trimmed: &str, indent: usize) {
        let Some(stmt) = classify_statement(trimmed, indent) else {
            return;
        };
        if self
            .prefixes
            .last()
            .is_some_and(|(open, _)| indent <= *open)
        {
            self.opaque_rest = true;
            return;
        }
        match stmt {
            Statement::MultilineResources(pending) => self.pending_resources = Some(pending),
            Statement::ResourcesBlock => self.prefixes.push((indent, None)),
            Statement::Scope(prefix, inline) => self.apply_scope(trimmed, indent, prefix, inline),
            Statement::Resources(actions) => self.push_routes(actions),
            Statement::Verb(path, handler) => self.push_routes(vec![(path, handler)]),
        }
    }

    fn apply_scope(&mut self, trimmed: &str, indent: usize, prefix: Option<String>, inline: bool) {
        if !inline {
            self.prefixes.push((indent, prefix));
            return;
        }
        if self.prefixes.iter().any(|(_, open)| open.is_none()) {
            return;
        }
        if let (Some(prefix), Some((path, handler))) = (
            prefix.as_deref(),
            resources::inline_scope_verb(trimmed).and_then(resources::parse_verb),
        ) {
            self.routes
                .push((join_all(&self.prefixes, Some(prefix), &path), handler));
        }
    }

    fn push_routes(&mut self, items: Vec<(String, String)>) {
        if self.prefixes.iter().any(|(_, prefix)| prefix.is_none()) {
            return;
        }
        for (path, handler) in items {
            self.routes
                .push((join_all(&self.prefixes, None, &path), handler));
        }
    }
}

fn classify_statement(trimmed: &str, indent: usize) -> Option<Statement> {
    if let Some((prefix, inline)) = resources::parse_scope(trimmed) {
        return Some(Statement::Scope(prefix, inline));
    }
    if let Some((path, handler)) = resources::parse_verb(trimmed) {
        return Some(Statement::Verb(path, handler));
    }
    let code = resources::code_without_comment(trimmed);
    if let Some(actions) = resources::parse_resources(code) {
        return Some(Statement::Resources(actions));
    }
    if resources::is_block_open(trimmed, code) {
        return Some(Statement::ResourcesBlock);
    }
    resources::start_multiline(trimmed, code, indent).map(Statement::MultilineResources)
}

fn join_all(prefixes: &[(usize, Option<String>)], extra: Option<&str>, path: &str) -> String {
    let prefix = prefixes
        .iter()
        .filter_map(|(_, prefix)| prefix.as_deref())
        .chain(extra)
        .fold(None, |acc, part| {
            Some(super::super::http_routes::join_route(acc.as_deref(), part))
        });
    super::super::http_routes::join_route(prefix.as_deref(), path)
}

fn is_end_line(trimmed: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix("end") else {
        return false;
    };
    rest.is_empty()
        || rest
            .chars()
            .next()
            .is_some_and(|ch| !ch.is_ascii_alphanumeric() && ch != '_')
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "elixir_http_tests.rs"]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "elixir_http_nested_resources_tests.rs"]
mod nested_resources_tests;
