/// Records producers and workers wherever they stand, in source order.
struct UsageVisitor<'p, 's> {
    program: &'p Program<'p>,
    source: &'s str,
    namespace_imports: HashMap<String, String>,
    processors: ProcessorImports<'p>,
    /// The caller's binding resolution, or one built the first time a binding
    /// has to be told apart.
    scoping: Option<&'p Scoping>,
    built: OnceCell<Semantic<'p>>,
    usage: QueueUsage,
}

impl UsageVisitor<'_, '_> {
    fn scoping(&self) -> &Scoping {
        self.scoping.unwrap_or_else(|| {
            let build = || SemanticBuilder::new().build(self.program).semantic;
            self.built.get_or_init(build).scoping()
        })
    }

    fn is_imported(&self, name: &str) -> bool {
        self.namespace_imports.contains_key(name)
            || self.usage.imports.iter().any(|(local, _)| local == name)
    }

    /// Whether a local declaration takes an imported name where `receiver`
    /// stands, so that the call is not one on the import.
    fn hides_import(&self, receiver: &IdentifierReference) -> bool {
        if !self.is_imported(receiver.name.as_str()) {
            return false;
        }
        let scoping = self.scoping();
        receiver
            .reference_id
            .get()
            .and_then(|reference| scoping.get_reference(reference).symbol_id())
            .is_some_and(|symbol| !scoping.symbol_flags(symbol).is_import())
    }

    fn record_enqueue(&mut self, call: &CallExpression) {
        let Some((receiver, method)) = extract_member_call(call) else {
            return;
        };
        if !matches!(method, "add" | "addBulk") {
            return;
        }
        let receiver_hidden = self.hides_import(receiver);
        let binding = receiver.name.as_str();
        let line = byte_offset_to_line(self.source, call.span.start as usize);
        let mut push = |job| {
            self.usage.enqueue_calls.push(EnqueueCall {
                binding: binding.to_string(),
                job,
                line,
                receiver_hidden,
            });
        };
        if method == "add" {
            push(call.arguments.first().and_then(literal_str));
        } else if let Some(jobs) = call.arguments.first().and_then(Argument::as_expression) {
            bulk_job_names(jobs).into_iter().for_each(push);
        }
    }

    fn record_worker(&mut self, new_expr: &NewExpression) {
        if !matches!(&new_expr.callee, Expression::Identifier(id) if id.name == "Worker") {
            return;
        }
        let processors_specifiers = self
            .processors
            .linked(new_expr, self.program, || self.scoping());
        self.usage.worker_declarations.push(WorkerDeclaration {
            queue_name: new_expr.arguments.first().and_then(literal_str),
            processors_specifiers,
            line: byte_offset_to_line(self.source, new_expr.span.start as usize),
        });
    }
}

impl<'a> Visit<'a> for UsageVisitor<'_, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.record_enqueue(call);
        walk::walk_call_expression(self, call);
    }

    fn visit_new_expression(&mut self, new_expr: &NewExpression<'a>) {
        self.record_worker(new_expr);
        walk::walk_new_expression(self, new_expr);
    }
}

/// If `call` is `<identifier>.<method>(...)`, return the identifier and method.
fn extract_member_call<'b, 'a>(
    call: &'b CallExpression<'a>,
) -> Option<(&'b IdentifierReference<'a>, &'b str)> {
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    let Expression::Identifier(object) = &member.object else {
        return None;
    };
    Some((object, member.property.name.as_str()))
}

fn literal_str(arg: &Argument) -> Option<String> {
    arg.as_expression().and_then(literal_str_expr)
}

fn literal_str_expr(expr: &Expression) -> Option<String> {
    if let Expression::StringLiteral(s) = expr {
        return Some(no_mistakes_ts_facts::ast::js_literal(s).into_owned());
    }
    None
}
