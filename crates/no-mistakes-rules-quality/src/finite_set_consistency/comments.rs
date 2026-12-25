pub(super) fn strip_sql_comments(source: &str) -> String {
    let mut stripped = String::with_capacity(source.len());
    let mut iter = source.chars().peekable();
    let mut quote = None;
    while let Some(ch) = iter.next() {
        if let Some(active_quote) = quote {
            stripped.push(ch);
            if ch == active_quote {
                if iter.peek() == Some(&active_quote) {
                    stripped.push(iter.next().expect("peeked quote exists"));
                } else {
                    quote = None;
                }
            }
            continue;
        }
        if ch == '\'' || ch == '"' {
            quote = Some(ch);
            stripped.push(ch);
            continue;
        }
        if ch == '-' && iter.peek() == Some(&'-') {
            iter.next();
            push_comment_separator(&mut stripped);
            for comment_ch in iter.by_ref() {
                if comment_ch == '\n' {
                    stripped.push('\n');
                    break;
                }
            }
            continue;
        }
        if ch == '/' && iter.peek() == Some(&'*') {
            iter.next();
            push_comment_separator(&mut stripped);
            let mut previous = '\0';
            for comment_ch in iter.by_ref() {
                if comment_ch == '\n' {
                    stripped.push('\n');
                }
                if previous == '*' && comment_ch == '/' {
                    break;
                }
                previous = comment_ch;
            }
            continue;
        }
        stripped.push(ch);
    }
    stripped
}

fn push_comment_separator(stripped: &mut String) {
    if !stripped.ends_with(char::is_whitespace) {
        stripped.push(' ');
    }
}
