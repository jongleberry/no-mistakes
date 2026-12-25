use super::super::cd::DirectoryHistory;
use super::super::pipeline::PipelineSettings;
use super::super::WorkingDir;

struct GroupFrame {
    end: usize,
    dir: WorkingDir,
    history: DirectoryHistory,
    depth: Option<i32>,
    conditional_cd: bool,
    pipeline: PipelineSettings,
    may_run_in_parent: bool,
}

pub(super) struct ScanContext {
    pub(super) dir: WorkingDir,
    pub(super) history: DirectoryHistory,
    pub(super) depth: i32,
    pub(super) conditional_cd: bool,
    pub(super) pipeline: PipelineSettings,
    pub(super) timeline: Vec<(usize, WorkingDir, PipelineSettings)>,
    groups: Vec<GroupFrame>,
}

impl ScanContext {
    pub(super) fn new(dir: WorkingDir, pipeline: PipelineSettings) -> Self {
        let timeline = vec![(0, dir.clone(), pipeline)];
        Self {
            dir,
            history: DirectoryHistory::default(),
            depth: 0,
            conditional_cd: false,
            pipeline,
            timeline,
            groups: Vec::new(),
        }
    }

    pub(super) fn close_groups(&mut self, index: usize, anchor: usize) {
        while let Some(frame) = self.groups.pop_if(|group| group.end == index) {
            if frame.may_run_in_parent {
                if self.dir != frame.dir {
                    self.dir = WorkingDir::Dynamic("Bash pipeline directory".to_string());
                }
                if self.history != frame.history {
                    self.history = DirectoryHistory::default();
                }
                self.pipeline = self.pipeline.join(frame.pipeline);
            } else {
                self.dir = frame.dir;
                self.history = frame.history;
                self.pipeline = frame.pipeline;
            }
            if let Some(depth) = frame.depth {
                self.depth = depth;
            }
            self.conditional_cd = frame.conditional_cd;
            self.timeline
                .push((anchor, self.dir.clone(), self.pipeline));
        }
    }

    pub(super) fn open_groups(&mut self, index: usize, opening: &[(usize, bool, bool)]) {
        for &(end, final_stage, restore_depth) in opening {
            let parent = self.pipeline.parent();
            if end > index && (!final_stage || parent != Some(true)) {
                self.groups.push(GroupFrame {
                    end,
                    dir: self.dir.clone(),
                    history: self.history.clone(),
                    depth: restore_depth.then_some(self.depth),
                    conditional_cd: self.conditional_cd,
                    pipeline: self.pipeline,
                    may_run_in_parent: final_stage && parent.is_none(),
                });
            }
        }
    }
}
