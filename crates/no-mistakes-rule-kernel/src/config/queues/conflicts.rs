use super::{EnqueueFactory, QueueNameFactory, WorkerFactory};

pub(super) fn queue_same(left: &QueueNameFactory, right: &QueueNameFactory) -> bool {
    left.name == right.name
}

pub(super) fn enqueue_same(left: &EnqueueFactory, right: &EnqueueFactory) -> bool {
    left == right
}

pub(super) fn worker_same(left: &WorkerFactory, right: &WorkerFactory) -> bool {
    left.name == right.name && left.processor == right.processor
}

pub(super) fn list_conflict<T>(
    left: &[T],
    right: &[T],
    same: impl Fn(&T, &T) -> bool,
    kind: &str,
) -> Option<String>
where
    T: Callee,
{
    for item in right {
        if let Some(existing) = left
            .iter()
            .find(|candidate| candidate.callee() == item.callee())
        {
            if !same(existing, item) {
                return Some(conflict_message(item.callee(), kind));
            }
        }
    }
    None
}

pub(super) fn within<T>(items: &[T], same: impl Fn(&T, &T) -> bool, kind: &str) -> Option<String>
where
    T: Callee,
{
    for (index, item) in items.iter().enumerate() {
        if let Some(message) =
            list_conflict(&items[..index], std::slice::from_ref(item), &same, kind)
        {
            return Some(message);
        }
    }
    None
}

fn conflict_message(callee: &str, kind: &str) -> String {
    format!("queue factory `{callee}` declares conflicting {kind} argument indexes")
}

pub(super) trait Callee {
    fn callee(&self) -> &str;
}

impl Callee for QueueNameFactory {
    fn callee(&self) -> &str {
        &self.callee
    }
}

impl Callee for EnqueueFactory {
    fn callee(&self) -> &str {
        &self.callee
    }
}

impl Callee for WorkerFactory {
    fn callee(&self) -> &str {
        &self.callee
    }
}
