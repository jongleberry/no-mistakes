use super::occurrence::TestOccurrence;
use crate::schema::RouteCoverageSource;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RouteOccurrence {
    pub source: RouteCoverageSource,
    pub occurrence: TestOccurrence<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RouteLink {
    pub source: RouteCoverageSource,
    pub entry_file: PathBuf,
    pub declaration_file: PathBuf,
    pub occurrence: TestOccurrence<String>,
}

pub type PreparedLinks = BTreeMap<RouteCoverageSource, Result<Vec<RouteLink>, String>>;

pub fn validate(sources: &[RouteCoverageSource]) -> anyhow::Result<()> {
    for source in sources {
        anyhow::ensure!(
            source.empty_required_field().is_none(),
            "routeCoverageSources requires project, include, routes, and helpers"
        );
        if let Some((_, route)) = source.first_noncanonical_route() {
            anyhow::bail!(
                "routeCoverageSources.routes requires exact canonical route identifiers: {route}"
            );
        }
        for helper in &source.helpers {
            anyhow::ensure!(
                helper.empty_field().is_none(),
                "routeCoverageSources.helpers requires a module, export, and a nonempty optional method"
            );
        }
    }
    Ok(())
}
