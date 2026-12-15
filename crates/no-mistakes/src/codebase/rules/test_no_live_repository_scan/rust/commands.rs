use super::super::config::AnalyzerCommand;
use syn::punctuated::Punctuated;
use syn::{Expr, ExprCall, ExprMethodCall, Lit, Token};

pub(super) enum RootArg {
    Unset,
    NonLive,
    Literal(String),
}

pub(super) struct CommandTrack {
    pub(super) name: String,
    pub(super) args: Vec<String>,
    pub(super) live_origins: Vec<(usize, &'static str)>,
    pub(super) cwd_live_origin: Option<(usize, &'static str)>,
    pub(super) expect_root_value: bool,
    pub(super) root_arg: RootArg,
}

pub(super) fn matched_analyzer<'a>(
    track: &CommandTrack,
    analyzers: &'a [AnalyzerCommand],
    fixture_dirs: &[&str],
) -> Option<(&'a AnalyzerCommand, usize, &'static str)> {
    let explicit_non_live = match &track.root_arg {
        RootArg::Unset => false,
        RootArg::NonLive => true,
        RootArg::Literal(val) => super::eval::is_non_live_root_literal(val, fixture_dirs),
    };
    let (line, origin) = track
        .live_origins
        .iter().min_by_key(|(_, origin)| *origin == super::provenance::UNRESOLVED)
        .copied()
        .or_else(|| (!explicit_non_live).then_some(track.cwd_live_origin).flatten())?;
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
            cwd_live_origin: None,
            expect_root_value: false,
            root_arg: RootArg::Unset,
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
    commands: &mut std::collections::BTreeMap<String, CommandTrack>,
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
        "arg" if call.args.len() == 1 => record_single_arg(track, &call.args[0], find_live),
        "args" if call.args.len() == 1 => {
            if let Some(hit) = find_live(&call.args[0]) {
                track.live_origins.push(hit);
            }
            record_args_collection(track, &call.args[0], find_live);
        }
        "current_dir" if call.args.len() == 1 => {
            if let Some(hit) = find_live(&call.args[0]) {
                track.cwd_live_origin.get_or_insert(hit);
            }
        }
        _ => {}
    }
}

fn record_single_arg(
    track: &mut CommandTrack,
    arg: &Expr,
    find_live: &impl Fn(&Expr) -> Option<(usize, &'static str)>,
) {
    let live = find_live(arg);
    if let Some(hit) = live {
        track.live_origins.push(hit);
    }
    let root = |kind| if live.is_none() { kind } else { RootArg::Unset };
    if let Some(s) = literal_str(arg) {
        if std::mem::take(&mut track.expect_root_value) {
            track.root_arg = root(RootArg::Literal(s.clone()));
        } else if s == "--root" {
            track.expect_root_value = true;
        } else if let Some(val) = s.strip_prefix("--root=") {
            track.root_arg = root(RootArg::Literal(val.to_string()));
        }
        track.args.push(s);
    } else if std::mem::take(&mut track.expect_root_value) {
        track.root_arg = root(RootArg::NonLive);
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

fn record_args_collection(
    track: &mut CommandTrack,
    expr: &Expr,
    find_live: &impl Fn(&Expr) -> Option<(usize, &'static str)>,
) {
    match expr {
        Expr::Reference(r) => record_args_collection(track, &r.expr, find_live),
        Expr::Array(arr) => arr
            .elems
            .iter()
            .for_each(|item| record_single_arg(track, item, find_live)),
        Expr::Macro(m) if m.mac.path.is_ident("vec") => {
            if let Ok(items) = m
                .mac
                .parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
            {
                items
                    .iter()
                    .for_each(|item| record_single_arg(track, item, find_live));
            }
        }
        _ => {}
    }
}
