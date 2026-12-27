use super::PipelinePosition;

/// The nesting of the text being read.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub(crate) parent: Option<usize>,
    pub(crate) depth: usize,
    pub(crate) arrays: bool,
    pub(crate) ifs_modified: bool,
    pub(crate) stdout_printed: bool,
    pub(crate) command_substitution: bool,
    pub(crate) process_substitution: bool,
    pub(crate) subshell: bool,
    pub(crate) subshell_scope: Option<(usize, usize)>,
    pub(crate) pipeline: Option<PipelinePosition>,
}
