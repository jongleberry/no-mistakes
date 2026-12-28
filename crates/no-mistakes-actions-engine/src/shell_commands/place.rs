use super::PipelinePosition;

/// The nesting of the text being read.
#[derive(Clone, Copy)]
pub struct Place {
    pub parent: Option<usize>,
    pub depth: usize,
    pub arrays: bool,
    pub ifs_modified: bool,
    pub stdout_printed: bool,
    pub command_substitution: bool,
    pub process_substitution: bool,
    pub subshell: bool,
    pub subshell_scope: Option<(usize, usize)>,
    pub pipeline: Option<PipelinePosition>,
}
