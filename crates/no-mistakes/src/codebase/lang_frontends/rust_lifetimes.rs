pub(crate) fn mask_rust_lifetimes(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    for (index, &ch) in chars.iter().enumerate() {
        if ch == '\'' && is_rust_lifetime(&chars, index) {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

fn is_rust_lifetime(chars: &[char], index: usize) -> bool {
    if !chars
        .get(index + 1)
        .is_some_and(|ch| unicode_ident::is_xid_start(*ch) || *ch == '_')
    {
        return false;
    }
    let mut end = index + 2;
    while chars
        .get(end)
        .is_some_and(|ch| unicode_ident::is_xid_continue(*ch))
    {
        end += 1;
    }
    chars.get(end) != Some(&'\'')
}
