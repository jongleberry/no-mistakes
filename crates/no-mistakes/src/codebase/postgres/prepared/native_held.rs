//! Shared native held-client projection for Go, C#, Swift, and Python.
mod csharp;
mod effect;
mod flow;
mod go;
pub(crate) mod model;
mod null_check;
mod python;
mod swift;
mod try_body;

pub(crate) use model::{NativeLang, Site, SiteKind};

pub(crate) fn lang_for_extension(ext: &str) -> Option<NativeLang> {
    match ext {
        "go" => Some(NativeLang::Go),
        "cs" => Some(NativeLang::CSharp),
        "swift" => Some(NativeLang::Swift),
        "py" => Some(NativeLang::Python),
        _ => None,
    }
}

pub(crate) fn collect_source(lang: NativeLang, source: &str) -> Result<Vec<Site>, String> {
    let module = match lang {
        NativeLang::Go => go::extract(source)?,
        NativeLang::CSharp => csharp::extract(source)?,
        NativeLang::Swift => swift::extract(source)?,
        NativeLang::Python => python::extract(source)?,
    };
    Ok(flow::analyze(lang, &module))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
