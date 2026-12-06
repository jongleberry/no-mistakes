use std::io::{self, Write};

pub(super) fn duplicate_stderr() -> io::Result<Box<dyn Write + Send>> {
    no_mistakes_invocation::platform::stdio::duplicate_stderr()
        .map(|writer| Box::new(writer) as Box<dyn Write + Send>)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
