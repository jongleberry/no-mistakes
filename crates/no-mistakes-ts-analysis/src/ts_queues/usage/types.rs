/// Scan `source` for queue usage patterns (enqueue calls and worker declarations).
///
/// Uses GlideMQ / BullMQ conventions:
/// - Enqueue: `<binding>.add('jobName', data)` or `<binding>.addBulk([{ name: 'jobName' }])`
/// - Worker:  `new Worker('queueName', handler)` where `handler` dispatches via
///   `processors[job.name]` from a namespace import `import * as processors from '...'`.
pub fn extract_queue_usage(source: &str) -> QueueUsage {
    let allocator = Allocator::default();
    let source_type = SourceType::ts();
    let ret = no_mistakes_ts_facts::ast::parse(
        std::path::Path::new("queue-usage.ts"),
        &allocator,
        source,
        source_type,
    );
    extract_queue_usage_from_program(&ret.program, source)
}

pub fn extract_queue_usage_from_program(program: &Program<'_>, source: &str) -> QueueUsage {
    let mut usage = QueueUsage::default();

    // Pass 1: collect named imports.
    for stmt in &program.body {
        if let Statement::ImportDeclaration(import_decl) = stmt {
            let src = no_mistakes_ts_facts::ast::js_literal(&import_decl.source);
            if let Some(specifiers) = &import_decl.specifiers {
                for spec in specifiers {
                    if let ImportDeclarationSpecifier::ImportSpecifier(s) = spec {
                        let local = s.local.name.as_str().to_string();
                        let exported = no_mistakes_ts_facts::ast::module_export_name(&s.imported);
                        usage
                            .imported_names
                            .push((local.clone(), exported.into_owned()));
                        usage.imports.push((local, src.to_string()));
                    }
                }
            }
        }
    }

    // Also include bindings from default imports (less common for queues, but handle for robustness).
    for stmt in &program.body {
        if let Statement::ImportDeclaration(import_decl) = stmt {
            let src = no_mistakes_ts_facts::ast::js_literal(&import_decl.source);
            if let Some(specifiers) = &import_decl.specifiers {
                for spec in specifiers {
                    if let ImportDeclarationSpecifier::ImportDefaultSpecifier(s) = spec {
                        let local = s.local.name.as_str().to_string();
                        usage.imports.push((local, src.to_string()));
                    }
                }
            }
        }
    }

    // Pass 2: scan statements for enqueue calls and Worker constructors.
    let processors = ProcessorModules::new(program);
    for stmt in &program.body {
        scan_stmt(stmt, source, &processors, &mut usage);
    }

    usage
}
