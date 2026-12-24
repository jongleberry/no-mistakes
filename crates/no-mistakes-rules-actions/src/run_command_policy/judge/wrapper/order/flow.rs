//! The ways out of a part of a script, each with its own path.

use super::path::Path;

/// How control leaves a command that does not simply go on.
#[derive(Clone, Copy, Debug)]
pub(in super::super) enum Jump {
    Exit,
    Return,
    Break,
    Continue,
}

#[derive(Clone, Copy)]
pub(super) struct Flow {
    pub(super) on: Path,
    exit: Path,
    returned: Path,
    broken: Path,
    next: Path,
}

impl Flow {
    pub(super) const NONE: Self = Self {
        on: Path::NONE,
        exit: Path::NONE,
        returned: Path::NONE,
        broken: Path::NONE,
        next: Path::NONE,
    };
    pub(super) const UNIT: Self = Self::on(Path::UNIT);
    /// What came before has run, and nothing is known of the rest.
    pub(super) const STOP: Self = Self {
        exit: Path::UNIT,
        ..Self::NONE
    };
    pub(super) const ANY: Self = Self {
        on: Path::UNIT,
        exit: Path::UNIT,
        returned: Path::UNIT,
        broken: Path::UNIT,
        next: Path::UNIT,
    };

    pub(super) const fn on(on: Path) -> Self {
        Self { on, ..Self::NONE }
    }

    pub(super) fn jump(jump: Jump) -> Self {
        let mut flow = Self::NONE;
        match jump {
            Jump::Exit => flow.exit = Path::UNIT,
            Jump::Return => flow.returned = Path::UNIT,
            Jump::Break => flow.broken = Path::UNIT,
            Jump::Continue => flow.next = Path::UNIT,
        }
        flow
    }

    fn each(self, other: Self, pick: impl Fn(Path, Path) -> Path) -> Self {
        Self {
            on: pick(self.on, other.on),
            exit: pick(self.exit, other.exit),
            returned: pick(self.returned, other.returned),
            broken: pick(self.broken, other.broken),
            next: pick(self.next, other.next),
        }
    }

    pub(super) fn either(self, other: Self) -> Self {
        self.each(other, Path::most)
    }

    /// This after `before`.
    pub(super) fn after(self, before: Path) -> Self {
        self.each(Self::NONE, |path, _| before.then(path))
    }

    pub(super) fn then(self, next: Self) -> Self {
        let left = Self {
            on: Path::NONE,
            ..self
        };
        left.either(next.after(self.on))
    }

    pub(super) fn beside(self, other: Path) -> Self {
        self.each(Self::NONE, |path, _| path.beside(other))
    }

    /// Whether a path leaves early. Outside a loop, function or subshell the end
    /// of the script does not count: what follows would never run otherwise.
    pub(super) fn leaves(&self, inside: bool) -> bool {
        let early = [self.returned, self.broken, self.next];
        early.iter().any(|path| !path.is_none()) || (inside && !self.exit.is_none())
    }

    /// What is certain when any of `options` may be the one that runs.
    pub(super) fn least(options: &[Self]) -> Self {
        let on = options.iter().map(|option| option.on).reduce(Path::least);
        Self {
            on: on.unwrap_or(Path::UNIT),
            ..Self::STOP
        }
    }

    /// Of one round of a loop: the path to the next round, and the ways out.
    pub(super) fn round(self) -> (Path, Self) {
        let leaves = Self {
            on: self.broken,
            broken: Path::NONE,
            next: Path::NONE,
            ..self
        };
        (self.on.most(self.next), leaves)
    }

    pub(super) fn called(self) -> Self {
        Self {
            on: self.on.most(self.returned),
            returned: Path::NONE,
            ..self
        }
    }

    /// Every way out, for a shell that ends here.
    pub(super) fn ended(self) -> Path {
        let jumps = self.returned.most(self.broken).most(self.next);
        self.on.most(self.exit).most(jumps)
    }
}
