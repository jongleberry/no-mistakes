use crate::download_integrity::words::Word;

pub(super) const RUBY_VAL_FLAGS: &[&str] = &["-I", "-r", "-E"];
pub(super) const PERL_VAL_FLAGS: &[&str] = &["-I", "-M", "-m"];
pub(super) const PYTHON_VAL_FLAGS: &[&str] = &["-W", "-X", "--check-hash-based-pycs"];
pub(super) const SUBCMD_VAL_FLAGS: &[&str] = &["--cwd", "--config", "-c", "--env-file"];

pub(super) fn directory_flag(text: &str, allow_pkg_flags: bool) -> bool {
    matches!(text, "--dir" | "--cwd")
        || text.starts_with("--dir=")
        || text.starts_with("--cwd=")
        || (allow_pkg_flags
            && (matches!(text, "-C" | "--prefix")
                || text.starts_with("--prefix=")
                || (text.starts_with("-C") && text.len() > 2)))
}

pub(super) fn noop_directory_flag(
    words: &[Word],
    idx: usize,
    allow_pkg_flags: bool,
) -> Option<usize> {
    let text = words.get(idx)?.text.as_str();
    if matches!(text, "--dir" | "--cwd") || (allow_pkg_flags && matches!(text, "-C" | "--prefix")) {
        let value = words.get(idx + 1)?.text.as_str();
        return (value == "." || value == "./").then_some(2);
    }
    let attached = text
        .strip_prefix("--dir=")
        .or_else(|| text.strip_prefix("--cwd="))
        .or_else(|| {
            allow_pkg_flags
                .then(|| text.strip_prefix("--prefix="))
                .flatten()
        })
        .or_else(|| {
            allow_pkg_flags
                .then(|| text.strip_prefix("-C").filter(|value| !value.is_empty()))
                .flatten()
        })?;
    (attached == "." || attached == "./").then_some(1)
}
