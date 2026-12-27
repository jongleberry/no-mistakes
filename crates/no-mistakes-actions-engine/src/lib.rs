//! Workflow, shell and Dockerfile documents, and the host that rules read them through.

#[doc(hidden)]
pub mod bourne;
pub mod bun;
#[doc(hidden)]
pub mod command_lex;
#[doc(hidden)]
pub mod docker_flags;
pub mod dockerfile_document;
pub mod file_matching;
pub mod host;
pub mod ids;
pub mod launchers;
pub mod reusable_reference;
pub mod shebang;
pub mod shell_escapes;
pub mod shell_words;
pub mod workflow_step_lines;
pub mod yaml_document;
#[doc(hidden)]
pub mod yaml_parallel;
#[doc(hidden)]
pub mod yaml_traversal;
pub mod download_integrity {
    pub mod words;
}
mod application_origin;
pub mod mask;
pub mod redirect_words;
pub mod shell_commands;
