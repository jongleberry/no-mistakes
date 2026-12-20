//! Render one argument for a copyable diagnostic command.
use std::borrow::Cow;

/// Return None when cmd and PowerShell cannot share a simple spelling.
pub fn argument(value: &str) -> Option<Cow<'_, str>> {
    render(value, cfg!(windows))
}

fn render(value: &str, windows: bool) -> Option<Cow<'_, str>> {
    if value.contains(char::is_control) {
        return None;
    }
    if !value.is_empty()
        && !(windows && value.starts_with('@'))
        && value.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || b"-_./=:@".contains(&b)
                || if windows { b == b'\\' } else { b == b',' }
        })
    {
        return Some(Cow::Borrowed(value));
    }
    (!windows).then(|| Cow::Owned(format!("'{}'", value.replace('\'', "'\\''"))))
}

#[cfg(test)]
mod tests;
