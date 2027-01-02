pub(crate) fn route_shape(pattern: &str) -> String {
    pattern
        .split('/')
        .map(|seg| {
            let mut out = String::with_capacity(seg.len());
            let mut chars = seg.chars().peekable();
            while let Some(ch) = chars.next() {
                out.push(ch);
                if ch == ':' {
                    while chars
                        .peek()
                        .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
                    {
                        chars.next();
                    }
                }
            }
            out
        })
        .collect::<Vec<_>>()
        .join("/")
}
