use super::super::config::AnalyzerCommand;
use syn::punctuated::Punctuated;
use syn::{Expr, ExprCall, ExprMethodCall, Lit, Token};

pub(super) struct CommandTrack {
    pub(super) name: String,
    pub(super) args: Vec<String>,
    pub(super) live_origins: Vec<(usize, &'static str)>,
}

pub(super) fn matched_analyzer<'a>(
    track: &CommandTrack,
    analyzers: &'a [AnalyzerCommand],
) -> Option<(&'a AnalyzerCommand, usize, &'static str)> {
    let &(line, origin) = track.live_origins.first()?;
    let analyzer = analyzers.iter().find(|analyzer| {
        analyzer.command == track.name
            && track.args.len() >= analyzer.args.len()
            && analyzer
                .args
                .iter()
                .enumerate()
                .all(|(i, expected)| track.args.get(i).is_some_and(|arg| arg == expected))
    })?;
    Some((analyzer, line, origin))
}

pub(super) fn extract_chain(
    expr: &Expr,
    find_live: &impl Fn(&Expr) -> Option<(usize, &'static str)>,
) -> Option<CommandTrack> {
    match expr {
        Expr::Call(call) => command_new_name(call).map(|name| CommandTrack {
            name,
            args: Vec::new(),
            live_origins: Vec::new(),
        }),
        Expr::MethodCall(call) => extract_chain_method(call, find_live),
        _ => None,
    }
}

pub(super) fn extract_chain_method(
    call: &ExprMethodCall,
    find_live: &impl Fn(&Expr) -> Option<(usize, &'static str)>,
) -> Option<CommandTrack> {
    let mut track = extract_chain(&call.receiver, find_live)?;
    record_method(&mut track, call, find_live);
    Some(track)
}

pub(super) fn record_chain_on_bound(
    call: &ExprMethodCall,
    commands: &mut std::collections::HashMap<String, CommandTrack>,
    find_live: &impl Fn(&Expr) -> Option<(usize, &'static str)>,
) -> bool {
    let mut chain = Vec::new();
    let mut cursor = &*call.receiver;
    while let Expr::MethodCall(inner) = cursor {
        chain.push(inner);
        cursor = &inner.receiver;
    }
    let Some(var) = super::provenance::root_ident(cursor) else {
        return false;
    };
    let Some(mut track) = commands.remove(&var) else {
        return false;
    };
    for inner in chain.into_iter().rev() {
        record_method(&mut track, inner, find_live);
    }
    record_method(&mut track, call, find_live);
    commands.insert(var, track);
    true
}

pub(super) fn record_method(
    track: &mut CommandTrack,
    call: &ExprMethodCall,
    find_live: &impl Fn(&Expr) -> Option<(usize, &'static str)>,
) {
    match call.method.to_string().as_str() {
        "arg" if call.args.len() == 1 => {
            if let Some(hit) = find_live(&call.args[0]) {
                track.live_origins.push(hit);
            }
            if let Some(s) = literal_str(&call.args[0]) {
                track.args.push(s);
            }
        }
        "args" if call.args.len() == 1 => {
            if let Some(hit) = find_live(&call.args[0]) {
                track.live_origins.push(hit);
            }
            track.args.extend(literal_strs_in_collection(&call.args[0]));
        }
        "current_dir" if call.args.len() == 1 => {
            if let Some(hit) = find_live(&call.args[0]) {
                track.live_origins.push(hit);
            }
        }
        _ => {}
    }
}

fn command_new_name(call: &ExprCall) -> Option<String> {
    let Expr::Path(func) = &*call.func else {
        return None;
    };
    let segs: Vec<_> = func.path.segments.iter().map(|s| s.ident.to_string()).collect();
    let tail: Vec<_> = segs.iter().map(String::as_str).collect();
    if !matches!(tail.as_slice(), [.., "Command", "new"]) || call.args.len() != 1 {
        return None;
    }
    if let Expr::Macro(m) = &call.args[0] {
        if m.mac.path.segments.last().is_some_and(|s| s.ident == "env") {
            if let Ok(lit) = syn::parse2::<syn::LitStr>(m.mac.tokens.clone()) {
                return lit.value().strip_prefix("CARGO_BIN_EXE_").map(str::to_string);
            }
        }
    }
    literal_str(&call.args[0]).and_then(|s| s.rsplit(['/', '\\']).next().map(str::to_string))
}

fn literal_str(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(l) => match &l.lit {
            Lit::Str(s) => Some(s.value()),
            _ => None,
        },
        Expr::Reference(r) => literal_str(&r.expr),
        _ => None,
    }
}

fn literal_strs_in_collection(expr: &Expr) -> Vec<String> {
    match expr {
        Expr::Reference(r) => literal_strs_in_collection(&r.expr),
        Expr::Array(arr) => arr.elems.iter().filter_map(literal_str).collect(),
        Expr::Macro(m) if m.mac.path.is_ident("vec") => m
            .mac
            .parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
            .map(|items| items.iter().filter_map(literal_str).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}
