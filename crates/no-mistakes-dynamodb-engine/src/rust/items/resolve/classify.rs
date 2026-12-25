//! Which declared types hold the SDK client.

use super::{Access, At, Res};
use crate::rust::items::{named::Named, ModuleItems};

impl ModuleItems {
    fn external(&self, ty: &Named, at: At<'_>) -> Option<Vec<String>> {
        if ty.absolute {
            return Some(ty.path.clone());
        }
        match self.path(&ty.path, at, true)? {
            Res::External(external) => Some(external),
            _ => None,
        }
    }

    pub(super) fn is_client(&self, ty: &Named, at: At<'_>, generics: &[String]) -> bool {
        if ty.generic || matches!(ty.path.as_slice(), [name] if generics.contains(name)) {
            return false;
        }
        self.external(ty, at).is_some_and(|path| {
            path.first().is_some_and(|s| s == "aws_sdk_dynamodb")
                && path.last().is_some_and(|s| s == "Client")
        })
    }

    pub(super) fn static_access(&self, ty: &Named, at: At<'_>) -> Option<Access> {
        if self.is_client(ty, at, &[]) {
            return Some(Access::Direct);
        }
        if !self.is_client(ty.argument.as_deref()?, at, &[]) {
            return None;
        }
        let container = self.external(ty, at)?;
        let container: Vec<&str> = container.iter().map(String::as_str).collect();
        match container.as_slice() {
            ["std", "sync", "LazyLock"] => Some(Access::Direct),
            ["std", "sync", "OnceLock"] | ["tokio" | "once_cell", "sync", "OnceCell"] => {
                Some(Access::Once)
            }
            _ => None,
        }
    }
}

/// The containers and the client a glob import is known to bring in.
pub(super) fn exports(glob: &[String], name: &str) -> bool {
    let glob: Vec<&str> = glob.iter().map(String::as_str).collect();
    matches!(
        (glob.as_slice(), name),
        (["aws_sdk_dynamodb"], "Client")
            | (["std", "sync"], "LazyLock" | "OnceLock")
            | (["tokio" | "once_cell", "sync"], "OnceCell")
    )
}
