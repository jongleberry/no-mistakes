//! Reads of a path written as `CARGO_MANIFEST_DIR` joined with literals. A read
//! counts only when it is the direct argument of a standard library reader, so
//! no later code can change the path.
use super::static_names::Names;
use proc_macro2::LineColumn;
use syn::parse::Parser;
use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, Token};

pub(crate) struct StaticRead {
    /// The path below the manifest directory, starting with `/`.
    pub(crate) relative: String,
    start: LineColumn,
    end: LineColumn,
}

impl StaticRead {
    pub(crate) fn covers(&self, at: LineColumn) -> bool {
        self.start <= at && at < self.end
    }

    pub(crate) fn line(&self) -> usize {
        self.start.line
    }
}

pub(super) fn find(syntax: &syn::File, names: Names<'_>) -> Vec<StaticRead> {
    let mut finder = Finder {
        names,
        found: Vec::new(),
    };
    finder.visit_file(syntax);
    finder.found
}

struct Finder<'a> {
    names: Names<'a>,
    found: Vec<StaticRead>,
}

impl<'ast> Visit<'ast> for Finder<'_> {
    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        match self.read(call) {
            Some(read) => self.found.push(read),
            None => visit::visit_expr_call(self, call),
        }
    }
}

const READERS: &[&[&str]] = &[
    &["std", "fs", "read_to_string"],
    &["std", "fs", "read"],
    &["std", "fs", "File", "open"],
];
const CONSTRUCTORS: &[&[&str]] = &[
    &["std", "path", "Path", "new"],
    &["std", "path", "PathBuf", "from"],
];

impl Finder<'_> {
    fn read(&self, call: &ExprCall) -> Option<StaticRead> {
        if !self.calls(call, READERS) || call.args.len() != 1 {
            return None;
        }
        let argument = peel(&call.args[0]);
        let relative = self.text(argument).or_else(|| self.path(argument))?;
        // The manifest directory alone is a directory, not one file.
        (!relative.is_empty()).then(|| StaticRead {
            relative,
            start: syn::spanned::Spanned::span(&*call.func).start(),
            end: call.paren_token.span.close().end(),
        })
    }

    fn calls(&self, call: &ExprCall, known: &[&[&str]]) -> bool {
        let Expr::Path(path) = &*call.func else {
            return false;
        };
        path.qself.is_none()
            && self
                .names
                .canonical(&path.path)
                .is_some_and(|name| known.iter().any(|known| name == *known))
    }

    // `concat!(env!(..), "/a")` or `format!("{}/a", env!(..))`.
    fn text(&self, expr: &Expr) -> Option<String> {
        let Expr::Macro(mac) = expr else { return None };
        let parser = syn::punctuated::Punctuated::<Expr, Token![,]>::parse_terminated;
        let arguments = parser.parse2(mac.mac.tokens.clone()).ok()?;
        let mut arguments = arguments.iter();
        match self.names.macro_name(&mac.mac)? {
            "concat" => {
                if !self.manifest_dir(arguments.next()?) {
                    return None;
                }
                let tail = arguments.map(literal).collect::<Option<Vec<_>>>()?.concat();
                tail.starts_with('/').then_some(tail)
            }
            "format" => {
                let template = literal(arguments.next()?)?;
                let tail = template.strip_prefix("{}")?;
                let plain = tail.starts_with('/') && !tail.contains(['{', '}']);
                (plain && self.manifest_dir(arguments.next()?) && arguments.next().is_none())
                    .then(|| tail.to_owned())
            }
            _ => None,
        }
    }

    // `Path::new(..)`, `PathBuf::from(..)` and the literals joined to them.
    fn path(&self, expr: &Expr) -> Option<String> {
        match peel(expr) {
            Expr::Call(call) if self.calls(call, CONSTRUCTORS) && call.args.len() == 1 => {
                let base = peel(&call.args[0]);
                if self.manifest_dir(base) {
                    return Some(String::new());
                }
                self.text(base)
            }
            Expr::MethodCall(join) if join.method == "join" && join.args.len() == 1 => {
                let tail = literal(&join.args[0])?;
                // An absolute argument would replace the manifest directory.
                if tail.is_empty() || tail.starts_with('/') {
                    return None;
                }
                Some(format!("{}/{tail}", self.path(&join.receiver)?))
            }
            _ => None,
        }
    }

    fn manifest_dir(&self, expr: &Expr) -> bool {
        let Expr::Macro(mac) = expr else { return false };
        self.names.macro_name(&mac.mac) == Some("env")
            && syn::parse2::<syn::LitStr>(mac.mac.tokens.clone())
                .is_ok_and(|name| name.value() == "CARGO_MANIFEST_DIR")
    }
}

fn peel(expr: &Expr) -> &Expr {
    match expr {
        Expr::Reference(inner) => peel(&inner.expr),
        Expr::Paren(inner) => peel(&inner.expr),
        Expr::Group(inner) => peel(&inner.expr),
        _ => expr,
    }
}

fn literal(expr: &Expr) -> Option<String> {
    super::includes_fixtures::expr_lit_str(expr)
}
