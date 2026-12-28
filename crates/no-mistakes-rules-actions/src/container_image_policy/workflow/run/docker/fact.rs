//! Docker command facts judged by the run-step scanner.

use super::target::DockerTarget;

pub(in crate::container_image_policy::workflow::run) struct Reference {
    pub(in crate::container_image_policy::workflow::run) text: String,
    pub(in crate::container_image_policy::workflow::run) identity: Option<String>,
    pub(in crate::container_image_policy::workflow::run) offset: usize,
}

pub(in crate::container_image_policy::workflow::run) struct ImageUse {
    pub(in crate::container_image_policy::workflow::run) kind: &'static str,
    pub(in crate::container_image_policy::workflow::run) reference: Reference,
    pub(in crate::container_image_policy::workflow::run) pull_always: bool,
    pub(in crate::container_image_policy::workflow::run) target: DockerTarget,
}

pub(in crate::container_image_policy::workflow::run) enum Fact {
    Use(ImageUse),
    Built {
        tags: Vec<Reference>,
        target: DockerTarget,
        uncertain_output: bool,
    },
    Removed {
        references: Vec<Reference>,
        target: DockerTarget,
        unreadable: bool,
    },
    Pruned {
        target: DockerTarget,
    },
    Unknown {
        option: String,
        offset: usize,
    },
    Shadowed {
        offset: usize,
    },
}
