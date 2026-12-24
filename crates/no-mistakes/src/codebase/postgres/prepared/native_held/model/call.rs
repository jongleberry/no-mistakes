//! A call that is neither a checkout nor a query.

#[derive(Clone, Debug)]
pub(crate) struct CallIr {
    pub line: usize,
    pub callee: String,
    pub local_name: Option<String>,
    pub external_modules: Vec<String>,
    pub arg_names: Vec<Option<String>>,
    pub kw_args: Vec<(String, Option<String>)>,
}

impl CallIr {
    pub(in super::super) fn passed_names(&self) -> impl Iterator<Item = &String> {
        let kw_args = self.kw_args.iter().filter_map(|(_, value)| value.as_ref());
        self.arg_names.iter().flatten().chain(kw_args)
    }
}
