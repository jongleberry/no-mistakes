use syn::punctuated::Punctuated;
use syn::{Expr, Lit, Meta, Token};

// The CLI has no target argument. Use host facts for known predicates and
// retain possible edges for target triples and predicates we cannot decide.
pub(super) fn inactive(platform: &str) -> bool {
    let Ok(Meta::List(cfg)) = syn::parse_str::<Meta>(platform) else {
        return false;
    };
    cfg.path.is_ident("cfg")
        && cfg.parse_args::<Meta>().ok().and_then(|m| evaluate(&m)) == Some(false)
}

fn evaluate(meta: &Meta) -> Option<bool> {
    use std::env::consts::{ARCH, FAMILY, OS};
    let key = meta.path().get_ident()?.to_string();
    match meta {
        Meta::Path(_) if matches!(key.as_str(), "unix" | "windows") => Some(key == FAMILY),
        Meta::NameValue(pair) => {
            let Expr::Lit(value) = &pair.value else {
                return None;
            };
            let Lit::Str(value) = &value.lit else {
                return None;
            };
            let actual = match key.as_str() {
                "target_os" => OS,
                "target_family" => FAMILY,
                "target_arch" => ARCH,
                _ => return None,
            };
            Some(value.value() == actual)
        }
        Meta::List(list) => {
            let items = list
                .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
                .ok()?;
            let values = items.iter().map(evaluate);
            match key.as_str() {
                "not" => Some(!evaluate(items.first()?)?),
                "any" => Some(values.collect::<Option<Vec<_>>>()?.contains(&true)),
                "all" => Some(!values.collect::<Option<Vec<_>>>()?.contains(&false)),
                _ => None,
            }
        }
        _ => None,
    }
}
