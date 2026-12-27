// cspell:ignore starlette testclient
// Reuse the file-read visitor's scoped import bindings, including aliases,
// shadowing and deferred function bodies.
use super::Reads;
use ruff_python_ast::{Expr, ExprCall, FStringPartRef, InterpolatedStringElement};
use ruff_text_size::Ranged;

const CLIENT: &str = "<http client>";
const FLASK: &str = "<flask app>";

#[derive(Default)]
pub(in super::super) struct Clients {
    pub paths: Vec<String>,
    gaps: Vec<usize>,
    django: std::collections::BTreeSet<usize>,
}

impl Clients {
    pub(in super::super) fn gap_lines<'a>(
        &'a self,
        source: &'a str,
    ) -> impl Iterator<Item = usize> + 'a {
        self.gaps
            .iter()
            .map(|&offset| memchr::memchr_iter(b'\n', &source.as_bytes()[..offset]).count() + 1)
    }
}

impl Reads<'_, '_> {
    pub(super) fn django_methods(&mut self, class: &ruff_python_ast::StmtClassDef) {
        if class.bases().iter().any(|base| {
            self.named(base, "django.test.TestCase")
                || self.named(base, "django.test.SimpleTestCase")
        }) {
            for stmt in &class.body {
                if let ruff_python_ast::Stmt::FunctionDef(method) = stmt {
                    self.clients.django.insert(method.start().to_usize());
                }
            }
        }
    }

    pub(super) fn bind_django_client(&mut self, func: &ruff_python_ast::StmtFunctionDef) {
        if self.clients.django.contains(&func.start().to_usize()) {
            if let Some(first) = func.parameters.iter().next() {
                self.imports
                    .insert(first.name().to_string(), "<django test>".into());
            }
        }
    }

    pub(super) fn bind_client(&mut self, factory: Option<&str>, targets: &[Expr]) {
        if let Some(kind) = factory {
            for target in targets {
                if let Expr::Name(name) = target {
                    self.imports.insert(name.id.to_string(), kind.into());
                }
            }
        }
    }

    pub(super) fn factory(&self, value: &Expr) -> Option<&'static str> {
        let Expr::Call(call) = value else { return None };
        let func = &call.func;
        if self.named(func, "flask.Flask") {
            return Some(FLASK);
        }
        if let Expr::Attribute(a) = func.as_ref() {
            if a.attr.as_str() == "test_client"
                && (self.named(&a.value, FLASK) || self.factory(&a.value) == Some(FLASK))
            {
                return Some(CLIENT);
            }
        }
        [
            "requests.Session",
            "requests.session",
            "requests.sessions.Session",
            "httpx.Client",
            "httpx.AsyncClient",
            "django.test.Client",
            "django.test.AsyncClient",
            "django.test.client.Client",
            "fastapi.testclient.TestClient",
            "starlette.testclient.TestClient",
        ]
        .iter()
        .any(|name| self.named(func, name))
        .then_some(CLIENT)
    }

    pub(super) fn client_call(&mut self, call: &ExprCall) {
        let Expr::Attribute(a) = call.func.as_ref() else {
            return;
        };
        if !matches!(
            a.attr.as_str(),
            "get" | "post" | "put" | "delete" | "patch" | "head" | "options"
        ) {
            return;
        }
        let receiver = &a.value;
        let module = self.named(receiver, "requests") || self.named(receiver, "httpx");
        if !module
            && !self.named(receiver, "<django test>.client")
            && !self.named(receiver, CLIENT)
            && self.factory(receiver) != Some(CLIENT)
        {
            return;
        }
        let args = &call.arguments;
        let url = args
            .find_argument_value("url", 0)
            .or_else(|| args.find_keyword("path").map(|k| &k.value));
        let raw = match url {
            // Direct module literals already have ordinary (non-supplemental) edges.
            Some(Expr::StringLiteral(s)) if !module => s.value.to_str().to_owned(),
            Some(Expr::FString(f)) => template(&f.value),
            _ => return,
        };
        match local_path(&raw) {
            Ok(Some(path)) => self.clients.paths.push(path),
            Ok(None) => {}
            Err(()) => self.clients.gaps.push(call.start().to_usize()),
        }
    }
}

// The shared TypeScript route matcher uses :param for an interpolation.
// Keep a distinct sentinel until the authority and query have been removed.
fn template(value: &ruff_python_ast::FStringValue) -> String {
    let mut raw = String::new();
    for part in value.iter() {
        match part {
            FStringPartRef::Literal(s) => raw.push_str(&s.value),
            FStringPartRef::FString(f) => {
                for element in &f.elements {
                    match element {
                        InterpolatedStringElement::Literal(s) => raw.push_str(&s.value),
                        InterpolatedStringElement::Interpolation(_) => raw.push('\0'),
                    }
                }
            }
        }
    }
    raw
}

fn local_path(raw: &str) -> Result<Option<String>, ()> {
    use super::super::super::http_evidence::static_client_path;
    let path = raw.split(['?', '#']).next().unwrap_or_default();
    let Some(path) = path.strip_prefix('\0') else {
        let normalized = path.replace('\0', ":param");
        let local = static_client_path(&normalized, false);
        if local.is_some() || !path.contains('\0') {
            return Ok(local);
        }
        // A fixed foreign authority is outside the configured route graph.
        if let Some(rest) = path
            .strip_prefix("//")
            .or_else(|| path.split_once("://").map(|(_, rest)| rest))
        {
            let authority = rest.split('/').next().unwrap_or_default();
            if !authority.contains('\0')
                && static_client_path(&format!("https://{authority}/"), false).is_none()
            {
                return Ok(None);
            }
        }
        return Err(());
    };
    // A base URL can precede a recognizable path. With only holes left
    // there is no static anchor to distinguish unrelated services.
    if !path.starts_with('/') || !path.split('/').any(|s| !s.is_empty() && !s.contains('\0')) {
        return Err(());
    }
    static_client_path(&path.replace('\0', ":param"), false)
        .map(Some)
        .ok_or(())
}
