use serde::Deserialize;
use url::Url;

#[derive(Clone, Default, Deserialize)]
pub(super) struct Git {
    pub git: Option<String>,
    branch: Option<String>,
    tag: Option<String>,
    rev: Option<String>,
}

impl Git {
    pub fn matches(&self, locked: &Url, unversioned: bool) -> bool {
        let Some(url) = self.git.as_deref() else {
            return false;
        };
        let mut pairs = locked.query_pairs();
        let selector = pairs.next();
        let expected = self
            .branch
            .as_deref()
            .map(|v| ("branch", v))
            .or_else(|| self.tag.as_deref().map(|v| ("tag", v)))
            .or_else(|| self.rev.as_deref().map(|v| ("rev", v)));
        // Cargo v1/v2 encoded an explicit master as the default Git branch.
        let actual = selector.as_ref().map(|(k, v)| (k.as_ref(), v.as_ref()));
        let legacy_master =
            unversioned && actual.is_none() && expected == Some(("branch", "master"));
        (actual == expected || legacy_master)
            && pairs.next().is_none()
            && same_repository(url, locked.as_str())
    }
}

pub(super) fn same_repository(a: &str, b: &str) -> bool {
    let (Ok(a), Ok(b)) = (Url::parse(a), Url::parse(b)) else {
        return false;
    };
    canonical(a) == canonical(b)
}

pub(super) fn canonical(mut url: Url) -> Url {
    url.set_query(None);
    url.set_fragment(None);
    let path = url.path().trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let mut path = path.to_owned();
    if url.host_str() == Some("github.com") {
        path.make_ascii_lowercase();
    }
    url.set_path(&path);
    url
}

pub(super) fn explicit_master_repository(source: &str) -> Option<Url> {
    let url = Url::parse(source.strip_prefix("git+")?).ok()?;
    let explicit = {
        let mut pairs = url.query_pairs();
        pairs
            .next()
            .is_some_and(|(key, value)| key == "branch" && value == "master")
            && pairs.next().is_none()
    };
    explicit.then(|| canonical(url))
}
