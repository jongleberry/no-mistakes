use napi::{Env, Result, Task};

pub struct RunCliTask {
    args: Vec<String>,
}

impl RunCliTask {
    pub fn new(args: Vec<String>) -> Self {
        Self { args }
    }
}

impl Task for RunCliTask {
    type Output = u32;
    type JsValue = u32;

    fn compute(&mut self) -> Result<Self::Output> {
        Ok(u32::from(no_mistakes::cli_entry::run_from_args(
            std::mem::take(&mut self.args),
        )))
    }

    fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
        Ok(output)
    }
}
