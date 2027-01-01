//! Source-only capabilities do not acquire a filesystem invocation lock.
use napi::{bindgen_prelude::Buffer, Env, Task};

pub struct PureJsonTask {
    input: Buffer,
    run: fn(serde_json::Value) -> napi::Result<String>,
}

impl PureJsonTask {
    pub(crate) fn new(input: Buffer, run: fn(serde_json::Value) -> napi::Result<String>) -> Self {
        Self { input, run }
    }
}

impl Task for PureJsonTask {
    type Output = Buffer;
    type JsValue = Buffer;
    fn compute(&mut self) -> napi::Result<Buffer> {
        compute_pure_with_spawner(
            self.input.as_ref(),
            self.run,
            no_mistakes::invocation::stack::spawn_analysis_thread,
        )
        .map(Buffer::from)
    }
    fn resolve(&mut self, _: Env, output: Buffer) -> napi::Result<Buffer> {
        Ok(output)
    }
}

pub(super) fn compute_pure_with_spawner(
    input: &[u8],
    run: impl FnOnce(serde_json::Value) -> napi::Result<String> + Send,
    spawn: impl FnOnce(
        usize,
        Box<dyn FnOnce() -> napi::Result<Vec<u8>> + Send + '_>,
    ) -> std::io::Result<napi::Result<Vec<u8>>>,
) -> napi::Result<Vec<u8>> {
    no_mistakes::invocation::stack::run_with_analysis_stack_with(
        || {
            let input = serde_json::from_str(super::utf8_json_bytes(input)?)
                .map_err(|error| napi::Error::from_reason(error.to_string()))?;
            super::observed::execute_pure_bytes(input, run)
        },
        spawn,
    )
    .map_err(|error| {
        napi::Error::from_reason(format!("failed to start analysis worker thread: {error}"))
    })?
}

#[cfg(test)]
mod tests;
