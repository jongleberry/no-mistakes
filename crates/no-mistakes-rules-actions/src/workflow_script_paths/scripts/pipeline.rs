use super::ScriptHit;

#[derive(Clone, Copy)]
pub(super) enum UncertainOption {
    Lastpipe,
    Monitor,
    Both,
}

pub(super) struct PipelineUncertainty {
    pub(super) option: UncertainOption,
    pub(super) hit: ScriptHit,
}

#[derive(Clone, Copy)]
pub(super) struct PipelineSettings {
    lastpipe: Option<bool>,
    monitor: Option<bool>,
}

impl PipelineSettings {
    pub(super) const fn known(lastpipe: bool) -> Self {
        Self {
            lastpipe: Some(lastpipe),
            monitor: Some(false),
        }
    }

    pub(super) fn parent(self) -> Option<bool> {
        match (self.lastpipe, self.monitor) {
            (Some(false), _) | (_, Some(true)) => Some(false),
            (Some(true), Some(false)) => Some(true),
            _ => None,
        }
    }

    pub(super) fn set_lastpipe(&mut self, enabled: bool) {
        self.lastpipe = Some(enabled);
    }

    pub(super) fn uncertain(&mut self, option: UncertainOption) {
        if matches!(option, UncertainOption::Lastpipe | UncertainOption::Both) {
            self.lastpipe = None;
        }
        if matches!(option, UncertainOption::Monitor | UncertainOption::Both) {
            self.monitor = None;
        }
    }

    pub(super) fn join(self, other: Self) -> Self {
        Self {
            lastpipe: self.lastpipe.filter(|_| self.lastpipe == other.lastpipe),
            monitor: self.monitor.filter(|_| self.monitor == other.monitor),
        }
    }
}
