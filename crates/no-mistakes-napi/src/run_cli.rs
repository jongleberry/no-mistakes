use napi::{Env, Result, Task};

pub struct RunCliTask {
    args: Vec<String>,
    own_process: bool,
}

impl RunCliTask {
    pub fn new(args: Vec<String>, own_process: bool) -> Self {
        Self { args, own_process }
    }
}

impl Task for RunCliTask {
    type Output = u32;
    type JsValue = u32;

    fn compute(&mut self) -> Result<Self::Output> {
        Ok(u32::from(
            no_mistakes::cli_entry::run_from_args_with_options(
                std::mem::take(&mut self.args),
                self.own_process,
            ),
        ))
    }

    fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
        Ok(output)
    }
}
