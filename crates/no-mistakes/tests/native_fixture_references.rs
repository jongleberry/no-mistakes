use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Expr, ItemMod, Lit, Meta};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture_reference(value: &str) -> Option<String> {
    let normalized = value.replace('\\', "/");
    let mut starts = ["fixtures/", "test-cases/"]
        .iter()
        .filter_map(|prefix| normalized.find(prefix))
        .collect::<Vec<_>>();
    starts.sort_unstable();
    let start = starts.first().copied()?;
    let reference = normalized[start..].trim_end_matches('/');
    let mut parts = Vec::new();
    for part in reference.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

fn lit_str(expr: &Expr) -> Option<&syn::LitStr> {
    match expr {
        Expr::Lit(lit) => match &lit.lit {
            Lit::Str(value) => Some(value),
            _ => None,
        },
        _ => None,
    }
}

fn path_attr(item: &ItemMod) -> Option<(String, proc_macro2::Span)> {
    for attr in &item.attrs {
        if !attr.path().is_ident("path") {
            continue;
        }
        if let Meta::NameValue(value) = &attr.meta {
            if let Some(lit) = lit_str(&value.value) {
                return Some((lit.value(), lit.span()));
            }
        }
    }
    None
}

fn resolve_module(file: &Path, name: &str, explicit: Option<&str>) -> Option<PathBuf> {
    let directory = file.parent()?;
    if let Some(explicit) = explicit {
        let path = directory.join(explicit);
        return path.is_file().then_some(path);
    }
    let stem = file.file_stem()?.to_str()?;
    [
        directory.join(format!("{name}.rs")),
        directory.join(name).join("mod.rs"),
        directory.join(stem).join(format!("{name}.rs")),
        directory.join(stem).join(name).join("mod.rs"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

struct ModuleRef {
    name: String,
    explicit: Option<String>,
    span: proc_macro2::Span,
}

struct Scanner<'a> {
    file: &'a Path,
    function: Option<String>,
    references: &'a mut BTreeSet<String>,
    unresolved: &'a mut Vec<String>,
    modules: Vec<ModuleRef>,
    scopes: Vec<HashMap<String, bool>>,
    constants: HashMap<String, String>,
}

impl Scanner<'_> {
    fn lookup_fixture_binding(&self, path: &syn::ExprPath) -> bool {
        if path.path.segments.len() != 1 {
            return false;
        }
        let name = path.path.segments[0].ident.to_string();
        for scope in self.scopes.iter().rev() {
            if let Some(fixture) = scope.get(&name) {
                return *fixture;
            }
        }
        false
    }

    fn expr_is_fixture_root(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Call(call) => match &*call.func {
                Expr::Path(path) => path
                    .path
                    .segments
                    .last()
                    .is_some_and(|segment| segment.ident == "materialize"),
                _ => false,
            },
            Expr::MethodCall(call) if call.method == "join" => {
                self.expr_is_fixture_root(&call.receiver)
                    || call.args.iter().any(|argument| {
                        lit_str(argument)
                            .and_then(|lit| fixture_reference(&lit.value()))
                            .is_some()
                            || self.expr_is_fixture_root(argument)
                    })
            }
            Expr::MethodCall(call) => {
                self.env_fixture_base(expr) || self.expr_is_fixture_root(&call.receiver)
            }
            Expr::Path(path) => self.lookup_fixture_binding(path),
            Expr::Reference(reference) => self.expr_is_fixture_root(&reference.expr),
            _ => false,
        }
    }

    fn env_fixture_base(&self, expr: &Expr) -> bool {
        let Expr::MethodCall(map) = expr else {
            return false;
        };
        if map.method != "map" {
            return false;
        }
        let Expr::Call(call) = &*map.receiver else {
            return false;
        };
        let Expr::Path(path) = &*call.func else {
            return false;
        };
        if !matches!(
            path.path.segments.last(),
            Some(segment) if segment.ident == "var" || segment.ident == "var_os"
        ) {
            return false;
        }
        let value = match call.args.first() {
            Some(Expr::Lit(lit)) => match &lit.lit {
                Lit::Str(value) => Some(value.value()),
                _ => None,
            },
            Some(Expr::Path(path)) if path.path.segments.len() == 1 => self
                .constants
                .get(&path.path.segments[0].ident.to_string())
                .cloned(),
            _ => None,
        };
        value.is_some_and(|name| name.contains("FIXTURE"))
    }

    fn failure(&mut self, span: proc_macro2::Span, message: &str) {
        let line = span.start().line;
        self.unresolved
            .push(format!("{}:{line}: {message}", self.file.display()));
    }

    fn add_literal(&mut self, lit: &syn::LitStr) {
        if let Some(reference) = fixture_reference(&lit.value()) {
            self.references.insert(reference);
        }
    }

    fn scan_join(&mut self, node: &syn::ExprMethodCall) {
        let mut calls = vec![node];
        let mut current: &Expr = &node.receiver;
        while let Expr::MethodCall(call) = current {
            if call.method != "join" {
                break;
            }
            calls.push(call);
            current = &call.receiver;
        }
        let receiver_fixture_root =
            matches!(current, Expr::Path(path) if self.expr_is_fixture_root(current));
        let receiver_unknown_fixture = !receiver_fixture_root
            && matches!(current, Expr::Path(path) if path.path.segments.iter().any(|segment| {
                segment.ident.to_string().to_lowercase().contains("fixture")
            }));
        let mut parts = Vec::new();
        let mut dynamic = false;
        let mut fixture_related = receiver_unknown_fixture;
        for call in calls.iter().rev() {
            let Some(argument) = call.args.first() else {
                continue;
            };
            if let Some(lit) = lit_str(argument) {
                let value = lit.value();
                fixture_related |= value.contains("fixtures") || value.contains("test-cases");
                parts.push(value);
            } else {
                dynamic = true;
                fixture_related |= matches!(argument, Expr::Path(path) if !self.expr_is_fixture_root(argument) && path.path.segments.iter().any(|segment| segment.ident.to_string().to_lowercase().contains("fixture")));
            }
        }
        if !parts.is_empty() {
            if let Some(reference) = fixture_reference(&parts.join("/")) {
                self.references.insert(reference);
                return;
            }
        }
        if receiver_fixture_root {
            return;
        }
        if fixture_related
            && (dynamic || receiver_unknown_fixture)
            && self.function.as_deref() != Some("materialize")
        {
            self.failure(node.span(), "unresolved fixture path");
        }
    }
}

fn pattern_idents<'a>(pat: &'a syn::Pat, idents: &mut Vec<&'a syn::Ident>) {
    match pat {
        syn::Pat::Ident(ident) => idents.push(&ident.ident),
        syn::Pat::Or(or) => {
            for case in &or.cases {
                pattern_idents(case, idents);
            }
        }
        syn::Pat::Paren(paren) => pattern_idents(&paren.pat, idents),
        syn::Pat::Reference(reference) => pattern_idents(&reference.pat, idents),
        syn::Pat::Slice(slice) => {
            for elem in &slice.elems {
                pattern_idents(elem, idents);
            }
        }
        syn::Pat::Struct(strukt) => {
            for field in &strukt.fields {
                pattern_idents(&field.pat, idents);
            }
        }
        syn::Pat::Tuple(tuple) => {
            for elem in &tuple.elems {
                pattern_idents(elem, idents);
            }
        }
        syn::Pat::TupleStruct(tuple) => {
            for elem in &tuple.elems {
                pattern_idents(elem, idents);
            }
        }
        _ => {}
    }
}

impl Visit<'_> for Scanner<'_> {
    fn visit_lit_str(&mut self, node: &syn::LitStr) {
        self.add_literal(node);
    }

    fn visit_block(&mut self, node: &syn::Block) {
        self.scopes.push(HashMap::new());
        visit::visit_block(self, node);
        self.scopes.pop();
    }

    fn visit_local(&mut self, node: &syn::Local) {
        visit::visit_local(self, node);
        let fixture = node
            .init
            .as_ref()
            .is_some_and(|init| self.expr_is_fixture_root(&init.expr));
        let mut idents = Vec::new();
        pattern_idents(&node.pat, &mut idents);
        if let Some(scope) = self.scopes.last_mut() {
            for ident in idents {
                scope.insert(ident.to_string(), fixture);
            }
        }
    }

    fn visit_expr_call(&mut self, node: &syn::ExprCall) {
        let materialize = match &*node.func {
            Expr::Path(path) => path
                .path
                .segments
                .last()
                .is_some_and(|segment| segment.ident == "materialize"),
            _ => false,
        };
        if materialize {
            let mut args = node.args.iter();
            let category = args.next().and_then(lit_str);
            let name = args.next().and_then(lit_str);
            if let (Some(category), Some(name)) = (category, name) {
                self.references
                    .insert(format!("fixtures/{}/{}", category.value(), name.value()));
            } else {
                self.failure(node.span(), "unresolved saved fixture materialization");
            }
        }
        visit::visit_expr_call(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &syn::ExprMethodCall) {
        if node.method == "join" {
            self.scan_join(node);
            for argument in &node.args {
                self.visit_expr(argument);
            }
            return;
        }
        visit::visit_expr_method_call(self, node);
    }

    fn visit_item_fn(&mut self, node: &syn::ItemFn) {
        let previous = self.function.replace(node.sig.ident.to_string());
        visit::visit_item_fn(self, node);
        self.function = previous;
    }

    fn visit_item_mod(&mut self, node: &ItemMod) {
        if node.content.is_none() {
            self.modules.push(ModuleRef {
                name: node.ident.to_string(),
                explicit: path_attr(node).map(|(path, _)| path),
                span: node.span(),
            });
        }
        visit::visit_item_mod(self, node);
    }
}

fn scan_file(
    file: &Path,
    references: &mut BTreeSet<String>,
    unresolved: &mut Vec<String>,
    seen: &mut HashSet<PathBuf>,
) {
    if !seen.insert(file.to_path_buf()) {
        return;
    }
    let source = fs::read_to_string(file).unwrap();
    let syntax = syn::parse_file(&source).unwrap();
    let mut constants = HashMap::new();
    for item in &syntax.items {
        if let syn::Item::Const(item) = item {
            if let Some(value) = lit_str(&item.expr) {
                constants.insert(item.ident.to_string(), value.value());
            }
        }
    }
    let mut scanner = Scanner {
        file,
        function: None,
        references,
        unresolved,
        modules: Vec::new(),
        scopes: Vec::new(),
        constants,
    };
    scanner.visit_file(&syntax);
    for module in scanner.modules {
        match resolve_module(file, &module.name, module.explicit.as_deref()) {
            Some(path) => scan_file(&path, references, unresolved, seen),
            None => {
                let line = module.span.start().line;
                unresolved.push(format!(
                    "{}:{line}: unresolved module {}",
                    file.display(),
                    module.name
                ));
            }
        }
    }
}

#[test]
fn native_fixture_references_are_native_inputs() {
    let root = workspace_root();
    let mut references = BTreeSet::new();
    let mut unresolved = Vec::new();
    scan_file(
        &root.join("crates/no-mistakes-invocation/tests/cli_smoke.rs"),
        &mut references,
        &mut unresolved,
        &mut HashSet::new(),
    );
    assert!(references.contains("fixtures/invocation/hung-fsmonitor"));
    assert!(unresolved.is_empty(), "{}", unresolved.join("\n"));
    let script = r#"
const { isNativeInput } = require(process.argv[1]);
const references = JSON.parse(process.env.NATIVE_FIXTURE_REFERENCES);
const uncovered = references.filter((reference) => {
  if (isNativeInput(reference)) return false;
  const probe = `${reference}/__no_mistakes_native_input_probe__`;
  return !isNativeInput(probe) || !isNativeInput(`${probe}.md`);
});
if (uncovered.length) {
  console.error(uncovered.join("\n"));
  process.exit(1);
}
"#;
    let output = Command::new("node")
        .arg("-e")
        .arg(script)
        .arg(root.join(".github/scripts/rust-input-scope.cjs"))
        .env(
            "NATIVE_FIXTURE_REFERENCES",
            serde_json::to_string(&references).unwrap(),
        )
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
