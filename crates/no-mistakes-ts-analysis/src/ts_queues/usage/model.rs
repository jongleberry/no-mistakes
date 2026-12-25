#[derive(Debug, Clone, PartialEq)]
pub struct EnqueueCall {
    /// Local binding identifier used (e.g. `emailsQueue`).
    pub binding: String,
    /// Job name literal if present.
    pub job: Option<String>,
    pub line: u32,
    /// A parameter or local declaration takes the imported name here, so the
    /// call is not one on the import. The graph gives no producer for it; test
    /// planning still counts it, since a test can pass the queue in.
    pub receiver_hidden: bool,
}

/// A `new Worker('queueName', handler)` declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkerDeclaration {
    /// Queue name string literal (e.g. `"emails"`), if present.
    pub queue_name: Option<String>,
    /// Import specifiers of the processors namespaces this worker is linked to
    /// (`import * as processors from '...'`), without repeats, in import order.
    pub processors_specifiers: Vec<String>,
    pub line: u32,
}

/// All queue-related usage patterns extracted from a source file.
#[derive(Debug, Default, Clone)]
pub struct QueueUsage {
    /// `(local_binding, import_specifier)` pairs for named imports.
    pub imports: Vec<(String, String)>,
    /// `(local_binding, exported_name)` for each of `imports`.
    pub imported_names: Vec<(String, String)>,
    pub enqueue_calls: Vec<EnqueueCall>,
    pub worker_declarations: Vec<WorkerDeclaration>,
}
