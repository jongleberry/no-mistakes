/// The wrapped commands that ran in turn before a point of the script, on every
/// path to it (`fewest`) and on any (`most`).
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct State {
    pub(super) fewest: usize,
    pub(super) most: usize,
    /// The same at the end of the background job that ends last.
    fewest_jobs: usize,
    most_jobs: usize,
}

/// Where two paths meet. `None` is a path that does not get there.
pub(super) fn join(one: Option<State>, other: Option<State>) -> Option<State> {
    let (Some(a), Some(b)) = (one, other) else {
        return one.or(other);
    };
    Some(State {
        fewest: a.fewest.min(b.fewest),
        most: a.most.max(b.most),
        fewest_jobs: a.fewest_jobs.min(b.fewest_jobs),
        most_jobs: a.most_jobs.max(b.most_jobs),
    })
}

impl State {
    /// After one more command.
    pub(super) fn next(self) -> Self {
        Self {
            fewest: self.fewest.saturating_add(1),
            most: self.most.saturating_add(1),
            ..self
        }
    }

    /// When a path to this point may not exist.
    pub(super) fn doubted(self) -> Self {
        Self {
            fewest: 0,
            fewest_jobs: 0,
            ..self
        }
    }

    /// After any number of commands.
    pub(super) fn unbounded(self) -> Self {
        Self {
            most: usize::MAX,
            ..self
        }
    }

    /// Whatever grew since `before` may go on growing.
    pub(super) fn endless(self, before: Self) -> Self {
        let grown = |now, before| if now > before { usize::MAX } else { now };
        Self {
            most: grown(self.most, before.most),
            most_jobs: grown(self.most_jobs, before.most_jobs),
            ..self
        }
    }

    /// `wait`, for `all` jobs or for one that is not followed.
    pub(super) fn waited(self, all: bool) -> Self {
        let jobs = if all { self.fewest_jobs } else { 0 };
        Self {
            fewest: self.fewest.max(jobs),
            most: self.most.max(self.most_jobs),
            ..self
        }
    }

    /// A subshell starts here. It cannot wait for the jobs of this shell.
    pub(super) fn shell(self) -> Self {
        Self {
            fewest_jobs: 0,
            most_jobs: 0,
            ..self
        }
    }

    /// The subshell has ended. Its jobs may go on, or have been waited for.
    pub(super) fn after_shell(self, shell: Self) -> Self {
        Self {
            fewest: shell.fewest,
            most: shell.most.max(shell.most_jobs),
            ..self
        }
    }

    pub(super) fn with_job(self, job: Self) -> Self {
        Self {
            fewest_jobs: self.fewest_jobs.max(job.fewest),
            most_jobs: self.most_jobs.max(job.most).max(job.most_jobs),
            ..self
        }
    }

    /// Both ran at the same time, and the shell waited for both.
    pub(super) fn beside(self, other: Self) -> Self {
        Self {
            fewest: self.fewest.max(other.fewest),
            most: self.most.max(other.most).max(other.most_jobs),
            ..self
        }
    }
}
