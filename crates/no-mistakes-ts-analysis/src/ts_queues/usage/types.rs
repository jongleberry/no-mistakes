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
    extract_queue_usage_from_program(&ret.program, source, None)
}

/// As `extract_queue_usage`, for a parsed program. Pass the program's `scoping`
/// when it is already built.
pub fn extract_queue_usage_from_program(
    program: &Program<'_>,
    source: &str,
    scoping: Option<&Scoping>,
) -> QueueUsage {
    let mut usage = QueueUsage::default();

    // Pass 1: collect named imports and namespace imports.
    let mut namespace_imports: HashMap<String, String> = HashMap::new(); // local → specifier
    let mut processors = ProcessorImports::default();
    for stmt in &program.body {
        if let Statement::ImportDeclaration(import_decl) = stmt {
            let src = no_mistakes_ts_facts::ast::js_literal(&import_decl.source);
            if let Some(specifiers) = &import_decl.specifiers {
                for spec in specifiers {
                    match spec {
                        ImportDeclarationSpecifier::ImportSpecifier(s) => {
                            let local = s.local.name.as_str().to_string();
                            let exported =
                                no_mistakes_ts_facts::ast::module_export_name(&s.imported);
                            usage
                                .imported_names
                                .push((local.clone(), exported.into_owned()));
                            usage.imports.push((local, src.to_string()));
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                            namespace_imports
                                .insert(s.local.name.as_str().to_string(), src.to_string());
                            processors.add(&s.local, &src);
                        }
                        _ => {}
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
                        usage
                            .imported_names
                            .push((local.clone(), "default".to_string()));
                        usage.imports.push((local, src.to_string()));
                    }
                }
            }
        }
    }

    // Pass 2: visit every node for enqueue calls and Worker constructors.
    let mut visitor = UsageVisitor {
        program,
        source,
        namespace_imports,
        processors,
        scoping,
        built: OnceCell::new(),
        usage,
    };
    visitor.visit_program(program);
    visitor.usage
}
