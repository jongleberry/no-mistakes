#[cfg(not(test))]
mod output {}
#[cfg(test)]
#[path = "preview.rs"]
mod output;

pub struct Label;

impl std::fmt::Display for Label {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("sample")
    }
}
