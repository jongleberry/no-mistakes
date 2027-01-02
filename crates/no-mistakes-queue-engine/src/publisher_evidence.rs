//! Facts for possible publisher bindings, calls and constructors.
use super::Import;
use crate::extract_model::WorkerSite;
use std::collections::HashMap;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(crate) enum Source {
    Unknown,
    Broadcast,
    Binding(u32),
    Factory(String),
    Imported(Import, bool),
    Constructor(Import),
}

#[derive(Clone, Debug)]
pub(crate) struct Stream {
    pub id: u32,
    pub binding: Option<String>,
    pub import: Import,
    pub name: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct PendingWorker {
    pub start: u32,
    pub local_all_jobs: bool,
    pub imported: Option<Vec<crate::extract_model::ProcessorModule>>,
    pub import: Import,
    pub worker: WorkerSite,
    pub factory: Option<Factory>,
}

#[derive(Clone, Debug)]
pub(crate) struct Factory {
    pub name: String,
    pub forwards: bool,
    pub parameter: Option<usize>,
    pub defaulted: bool,
}

impl Factory {
    pub fn record(self, file: &mut crate::extract_model::FileData, index: usize) {
        let worker = &mut file.workers[index];
        if self.forwards {
            file.forwarding
                .workers
                .insert(worker.line, self.name.clone());
        }
        file.forwarding.constructors.insert(index, self.name);
        if worker.broadcast && !worker.broadcast_uncertain {
            worker.broadcast_options_parameter = self.parameter;
            if self.defaulted {
                file.publishers.default_options.push(index);
            }
        }
    }
}

#[derive(Default, Clone, Debug)]
pub(crate) struct Data {
    pub values: HashMap<u32, Vec<Source>>,
    pub returns: HashMap<String, Vec<Source>>,
    pub exports: HashMap<String, u32>,
    pub streams: Vec<Stream>,
    pub default_options: Vec<usize>,
    pub omitted_options: Vec<usize>,
    pub workers: Vec<PendingWorker>,
}

/// Avoid embedding the publisher maps in every file payload.
#[derive(Default, Clone, Debug)]
pub(crate) struct Evidence(Option<Box<Data>>);
impl std::ops::Deref for Evidence {
    type Target = Data;
    fn deref(&self) -> &Data {
        static EMPTY: std::sync::LazyLock<Data> = std::sync::LazyLock::new(Data::default);
        self.0.as_deref().unwrap_or(&EMPTY)
    }
}
impl std::ops::DerefMut for Evidence {
    fn deref_mut(&mut self) -> &mut Data {
        self.0.get_or_insert_default()
    }
}
