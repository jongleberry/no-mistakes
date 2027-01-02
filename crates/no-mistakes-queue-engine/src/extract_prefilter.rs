use memchr::memmem;
use no_mistakes_rule_kernel::config::queues::QueueFactoryRoles;

pub(crate) fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    memmem::Finder::new(needle).find(haystack).is_some()
}

pub fn source_may_have_queue_facts(
    source: &str,
    factory_names: &[String],
    roles: &QueueFactoryRoles,
) -> bool {
    if factory_names.iter().any(|name| name.is_empty())
        || roles.queue.iter().any(|factory| factory.callee.is_empty())
        || roles
            .enqueue
            .iter()
            .any(|factory| factory.callee.is_empty())
        || roles.worker.iter().any(|factory| factory.callee.is_empty())
        || roles
            .job_scheduler
            .iter()
            .any(|factory| factory.callee.is_empty())
        || roles.enqueue_and_wait.iter().any(String::is_empty)
    {
        return true;
    }
    let haystack = source.as_bytes();
    const STATIC_NEEDLES: &[&[u8]] = &[
        b"bullmq",
        b"glide-mq",
        // Seed on the identifier, not `.add`: whitespace or `/* */` after the
        // dot (`q.\n add`, `q. add`, `q./*c*/add`) is still a static member
        // call. `add` also covers addBulk / addAndWait. `new Queue<T>` still
        // contains `new Queue`.
        b"add",
        b"addBulk",
        b"addAndWait",
        b"publish",
        b"Broadcast",
        b"waitUntilFinished",
        b"new Queue",
        b"new Worker",
        b"FlowProducer",
        b"upsertJobScheduler",
        b"getJob",
        b"getFailed",
        b"getCompleted",
        b"getJobs",
        b"RateLimitError",
        b"export *",
    ];
    commonjs_barrel_candidate(source)
        || STATIC_NEEDLES
            .iter()
            .any(|needle| contains_bytes(haystack, needle))
        || (contains_bytes(haystack, b"rateLimit") && contains_bytes(haystack, b"import"))
        || factory_names
            .iter()
            .any(|name| contains_bytes(haystack, name.as_bytes()))
        || roles
            .queue
            .iter()
            .any(|factory| contains_bytes(haystack, factory.callee.as_bytes()))
        || roles
            .enqueue
            .iter()
            .any(|factory| contains_bytes(haystack, factory.callee.as_bytes()))
        || roles
            .worker
            .iter()
            .any(|factory| contains_bytes(haystack, factory.callee.as_bytes()))
        || roles
            .job_scheduler
            .iter()
            .any(|factory| contains_bytes(haystack, factory.callee.as_bytes()))
        || roles
            .enqueue_and_wait
            .iter()
            .any(|name| contains_bytes(haystack, name.as_bytes()))
}

/// The same necessary condition used when indexing factory definitions.
pub fn may_define_sender(source: &str) -> bool {
    crate::enqueue_wrapper::returned::demand::body(source)
}

/// Deferred until there is a possible factory. Neither the name of the
/// imported binding nor the number or shape of arguments is constrained.
pub fn may_call_sender(source: &str) -> bool {
    let bytes = source.as_bytes();
    contains_bytes(bytes, b"import") && bytes.contains(&b'(')
}

pub(crate) fn commonjs_barrel_candidate(source: &str) -> bool {
    source.contains("exports") && no_mistakes_ts_facts::commonjs::may_need_scoping(source)
}

#[cfg(test)]
mod tests;
