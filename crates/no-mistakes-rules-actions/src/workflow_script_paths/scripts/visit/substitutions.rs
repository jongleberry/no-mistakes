use super::super::DirectoryFunctions;
use super::{descend, PipelineSettings, ScanState, ScriptHit, WorkingDir};
pub(in super::super) fn scan_substitutions(
    substitutions: &[(usize, usize, String)],
    timeline: &[(usize, WorkingDir, PipelineSettings)],
    functions: &DirectoryFunctions,
    state: &ScanState<'_>,
    hits: &mut Vec<ScriptHit>,
) {
    for (sub_line, start, body) in substitutions {
        let (_, active, pipeline) = timeline
            .iter()
            .filter(|(anchor, _, _)| *anchor <= *start)
            .max_by_key(|(anchor, _, _)| *anchor)
            .unwrap_or(&timeline[0]);
        let inherited = functions
            .iter()
            .filter(|(_, end)| *end <= start)
            .map(|(name, _)| (name.clone(), 0))
            .collect();
        descend(
            body,
            active.clone(),
            state.line_offset + sub_line,
            *pipeline,
            state.bash,
            &ScanState {
                inherited: &inherited,
                ..*state
            },
            hits,
        );
    }
}
