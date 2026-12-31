use proc_macro2::{Delimiter, TokenStream, TokenTree};

fn bracketed_doc(stream: &TokenStream) -> bool {
    matches!(
        stream.clone().into_iter().next(),
        Some(TokenTree::Ident(ident)) if ident == "doc"
    )
}

pub(super) fn tokens_have_doc(stream: &TokenStream) -> bool {
    let mut tokens = stream.clone().into_iter();
    while let Some(token) = tokens.next() {
        match token {
            TokenTree::Punct(punct) if punct.as_char() == '#' => {
                let mut lookahead = tokens.clone();
                let next = lookahead.next();
                let group = match next {
                    Some(TokenTree::Punct(bang)) if bang.as_char() == '!' => lookahead.next(),
                    other => other,
                };
                if matches!(
                    group,
                    Some(TokenTree::Group(group))
                        if group.delimiter() == Delimiter::Bracket && bracketed_doc(&group.stream())
                ) {
                    return true;
                }
            }
            TokenTree::Group(group) if tokens_have_doc(&group.stream()) => return true,
            _ => {}
        }
    }
    false
}
