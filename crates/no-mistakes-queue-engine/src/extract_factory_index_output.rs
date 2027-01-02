//! Facts the collector hands to the queue extraction pass.
use crate::class_fields::ClassFields;
use crate::extract_visitor::ProcessorBindings;
use no_mistakes_ts_analysis::ts_queues::object_bindings::ObjectBindings;

pub(crate) struct QueueIndex<'a> {
    pub queue_require: bool,
    pub static_require: bool,
    pub processor_consts: ProcessorBindings<'a>,
    pub processor_spans: Vec<(u32, u32, u32)>,
    pub object_bindings: ObjectBindings<'a>,
    pub class_fields: ClassFields<'a>,
}
