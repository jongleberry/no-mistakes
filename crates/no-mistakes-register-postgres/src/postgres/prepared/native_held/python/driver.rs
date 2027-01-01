//! Whether a Python file imports a PostgreSQL driver.
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_python_ast::Stmt;

/// Finds imports at any depth, such as those in a function or under `if TYPE_CHECKING:`.
pub(super) fn imports_driver(suite: &[Stmt]) -> bool {
    let mut imports = DriverImports(false);
    imports.visit_body(suite);
    imports.0
}

struct DriverImports(bool);

impl<'a> Visitor<'a> for DriverImports {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        self.0 |= match stmt {
            Stmt::Import(import) => import.names.iter().any(|alias| is_driver(&alias.name)),
            Stmt::ImportFrom(import) => {
                import.level == 0 && import.module.as_ref().is_some_and(|name| is_driver(name))
            }
            _ => false,
        };
        walk_stmt(self, stmt);
    }
}

fn is_driver(module: &str) -> bool {
    let package = module.split('.').next().unwrap_or(module);
    matches!(
        package,
        "aiopg" | "asyncpg" | "psycopg" | "psycopg2" | "psycopg_pool"
    )
}
