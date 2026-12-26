use anyhow::{Context, Result};
use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use std::path::Path;

use super::dynamic_imports::Collector;
pub use super::dynamic_imports::{DynamicImport, TestFacts};

pub fn extract(path: &Path, source: &str) -> Result<TestFacts> {
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).context(format!(
        "unsupported JavaScript/TypeScript file: {}",
        path.display()
    ))?;
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
    Ok(extract_program(source, &parsed.program))
}

fn extract_program<'a>(source: &str, program: &'a Program<'a>) -> TestFacts {
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program);
    let mut visitor = Collector::new(source, program, Some(&built.semantic));
    visitor.visit_program(program);
    visitor.into_facts()
}

#[cfg(test)]
mod tests;
