use super::ScopeScan;
use ruff_python_ast::visitor::Visitor;
use ruff_python_ast::PySourceType;
use ruff_python_parser::parse_unchecked_source;

mod imports;
use imports::ImportScan;
mod spawn;
mod stdlib;
mod visitor;
use visitor::PyScan;

pub(crate) fn scan_source(source: &str, scan: &mut ScopeScan) {
    let parsed = parse_unchecked_source(source, PySourceType::Python);
    if !parsed.errors().is_empty() {
        scan.hide("a tracked Python file cannot be parsed, so environment readers cannot be proven absent");
        return;
    }
    let mut imports = ImportScan::default();
    for statement in parsed.suite() {
        imports.visit_stmt(statement);
    }
    for root in &imports.module_roots {
        if spawn::is_spawn_module(root) {
            scan.hide(format!(
                "imports `{root}`, which loads or runs code outside visible analysis, so environment readers cannot be proven absent"
            ));
        } else if !stdlib::is_stdlib(root) {
            scan.hide(format!(
                "imports `{root}`, which is not a Python standard-library module, so it may read environment variables outside visible code"
            ));
        }
    }
    for root in &imports.relative_roots {
        if root.is_empty() {
            scan.hide("uses a relative import of a local module, which this check does not follow, so it may read environment variables outside visible code");
        } else {
            scan.hide(format!(
                "imports the local module `{root}` through a relative import, which this check does not follow, so it may read environment variables outside visible code"
            ));
        }
    }
    if imports.shadowed() {
        scan.hide("rebinds a Python `os` environment import or parameter, so environment readers cannot be proven");
        return;
    }
    let mut visitor = PyScan {
        scan,
        os_names: imports.os_names,
        environ_names: imports.environ_names,
        getenv_names: imports.getenv_names,
        spawn_names: imports.spawn_names,
        asyncio_names: imports.asyncio_names,
        pty_names: imports.pty_names,
    };
    for statement in parsed.suite() {
        visitor.visit_stmt(statement);
    }
}
