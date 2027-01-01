// cspell:ignore starlette testclient
// Reuse the file-read visitor's scoped import bindings, including aliases,
// shadowing and deferred function bodies.
use super::Reads;
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_python_ast::Stmt;
#[path = "python_client_formats.rs"]
mod formats;
#[path = "python_client_urls.rs"]
mod urls;
include!("python_client_projection.rs");
use ruff_python_ast::{Expr, ExprCall};
use ruff_text_size::Ranged;
use urls::{local_path, template};

const FLASK: &str = "<flask app>";
const CLIENT: &str = "<http client>";
include!("python_client_bases.rs");

#[derive(Default)]
pub(in super::super) struct Clients {
    calls: Vec<Call>,
    groups: Vec<BTreeSet<String>>,
    values: Vec<formats::Value>,
    constants: BTreeMap<String, String>,
    django: BTreeSet<usize>,
    classes: BTreeMap<usize, String>,
}

impl Reads<'_, '_> {
    pub(super) fn django_methods(&mut self, class: &ruff_python_ast::StmtClassDef) {
        if class.bases().iter().any(|base| {
            self.named(base, "django.test.TestCase")
                || self.named(base, "django.test.SimpleTestCase")
                || self.named(base, "django.test.TransactionTestCase")
                || self.named(base, "django.test.LiveServerTestCase")
        }) {
            for stmt in &class.body {
                if let ruff_python_ast::Stmt::FunctionDef(method) = stmt {
                    self.clients.django.insert(method.start().to_usize());
                }
            }
        }
    }

    pub(super) fn bind_django_client(&mut self, func: &ruff_python_ast::StmtFunctionDef) {
        if let Some(class) = self.clients.classes.get(&func.start().to_usize()) {
            if let Some(first) = func.parameters.iter().next() {
                self.imports
                    .insert(format!("<owner>{}", first.name()), class.clone());
            }
        }
        if self.clients.django.contains(&func.start().to_usize()) {
            if let Some(first) = func.parameters.iter().next() {
                self.imports
                    .insert(first.name().to_string(), "<django test>".into());
            }
        }
    }

    // A branch can leave both the module and a stub in scope. Match the
    // complete constructor path against each possible module, including aliases.
    fn factory_name(&self, expr: &Expr, target: &str) -> bool {
        match expr {
            Expr::Attribute(a) if target.contains('.') => {
                target.rsplit_once('.').is_some_and(|(base, field)| {
                    a.attr.as_str() == field && self.factory_name(&a.value, base)
                })
            }
            _ => binding(expr)
                .and_then(|key| self.imports.get(&key))
                .is_some_and(|name| {
                    name == target || self.clients.group(name).is_some_and(|g| g.contains(target))
                }),
        }
    }

    pub(super) fn factory(&self, value: &Expr) -> Option<String> {
        let Expr::Call(call) = value else { return None };
        let func = &call.func;
        if self.named(func, "flask.Flask") {
            return Some(FLASK.into());
        }
        if let Expr::Attribute(a) = func.as_ref() {
            if a.attr.as_str() == "test_client"
                && (self.named(&a.value, FLASK) || self.factory(&a.value).as_deref() == Some(FLASK))
            {
                return Some(CLIENT.into());
            }
        }
        if self.factory_name(func, "httpx.Client") || self.factory_name(func, "httpx.AsyncClient") {
            let base = match call.arguments.find_keyword("base_url").map(|k| &k.value) {
                Some(Expr::StringLiteral(s)) => s.value.to_str().to_owned(),
                Some(Expr::FString(f)) => template(&f.value),
                Some(_) => String::from('\0'),
                None if call.arguments.keywords.iter().any(|k| k.arg.is_none()) => {
                    String::from('\0')
                }
                None => String::new(),
            };
            return Some(format!("{CLIENT}{base}"));
        }
        [
            "requests.Session",
            "requests.session",
            "requests.sessions.Session",
            "django.test.Client",
            "django.test.AsyncClient",
            "django.test.client.Client",
            "fastapi.testclient.TestClient",
            "starlette.testclient.TestClient",
        ]
        .iter()
        .any(|name| self.factory_name(func, name))
        .then(|| CLIENT.into())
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
        let key = binding(receiver);
        let bound = key.as_ref().and_then(|k| self.imports.get(k));
        let factory = self.factory(receiver);
        let group = bound.and_then(|s| self.clients.group(s));
        let base = if module || (bound.is_none() && self.named(receiver, "<django test>.client")) {
            Some("")
        } else {
            factory
                .as_ref()
                .or(bound)
                .and_then(|s| s.strip_prefix(CLIENT))
        };
        let args = &call.arguments;
        let url = args
            .find_argument_value("url", 0)
            .or_else(|| args.find_keyword("path").map(|k| &k.value));
        let Some(expr) = url else { return };
        // Direct module literals already have ordinary edges. An unverified
        // receiver may be a mapping, so do not infer HTTP from a stored key.
        if matches!(expr, Expr::StringLiteral(_)) && base.is_none() && group.is_none() {
            return;
        }
        let value = if group.is_some() || base.is_some() || matches!(expr, Expr::FString(_)) {
            self.operand(expr)
        } else if let Some(value) = self.computed(expr) {
            value
        } else {
            return;
        };
        if base.is_none() && bound.is_none() && matches!(receiver.as_ref(), Expr::Name(_)) {
            return;
        }
        self.clients.calls.push(Call {
            method: a.attr.as_str().to_ascii_uppercase(),
            direct: module && matches!(expr, Expr::StringLiteral(_)),
            value,
            bases: match group {
                Some(receivers) => receivers
                    .iter()
                    // A helper may return a mapping. Only a URL expression
                    // warrants an unresolved receiver, never an assumed local base.
                    .filter_map(|s| match s.as_str() {
                        HELPER if matches!(expr, Expr::StringLiteral(_)) => None,
                        HELPER => Some(None),
                        "requests" | "httpx" => Some(Some(String::new())),
                        _ => Some(s.strip_prefix(CLIENT).map(str::to_owned)),
                    })
                    .collect(),
                None => vec![base.map(str::to_owned)],
            },
            line: call.start().to_usize(),
        });
    }
}

include!("python_client_bindings.rs");
