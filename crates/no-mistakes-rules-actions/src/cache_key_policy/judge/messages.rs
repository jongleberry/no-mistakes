use super::super::options::Options;
use super::super::text::{hash_args, norm_literal_path};

pub(super) fn platform_message(path: &str, missing: &[String]) -> String {
    let list = missing
        .iter()
        .map(|part| format!("`{part}`"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "Cache key for `{path}` is missing platform fragments {list}. Add each fragment as its own expression, such as ${{{{ runner.os }}}}. A different context such as matrix.os does not satisfy runner.os."
    )
}

pub(super) fn digest_message(path: &str, lockfile: &str, key: &str, options: &Options) -> String {
    let hashed = hash_args(key)
        .iter()
        .any(|arg| norm_literal_path(arg) == lockfile);
    if hashed && !options.allow_hash_files {
        return format!(
            "Cache key for `{path}` calls hashFiles for `{lockfile}`, but allowHashFiles is false. Set allowHashFiles to true or add a preceding run step that writes a hash of `{lockfile}` to the GITHUB_OUTPUT name referenced by the key."
        );
    }
    format!(
        "Cache key for `{path}` does not prove a digest of `{lockfile}`. Use hashFiles('{lockfile}') when allowHashFiles is true, or a preceding run step that writes a hash of `{lockfile}` to the GITHUB_OUTPUT name referenced by the key."
    )
}

pub(super) fn missing_key(path: &str) -> String {
    format!(
        "Cache step for `{path}` has no key. Set key to include the configured platform fragments and a digest of the configured lockfile."
    )
}

pub(super) fn restore_message(path: &str) -> String {
    format!(
        "Cache for `{path}` sets restore-keys. Remove restore-keys so a partial prefix cannot restore another platform or lockfile, or set rejectRestoreKeys to false."
    )
}
