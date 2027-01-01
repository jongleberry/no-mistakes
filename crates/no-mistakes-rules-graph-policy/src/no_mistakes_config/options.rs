use anyhow::{bail, Result};
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) check_routes: Vec<CheckRouteExpectation>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct CheckRouteExpectation {
    pub(crate) files: Vec<String>,
    pub(crate) programs: Vec<String>,
    pub(crate) expect: Option<Vec<String>>,
    pub(crate) include: Vec<String>,
    pub(crate) forbid: Vec<String>,
    pub(crate) allow_missing: bool,
    pub(crate) skip_always: bool,
}

impl Options {
    pub(crate) fn validate(&self) -> Result<()> {
        for (index, route) in self.check_routes.iter().enumerate() {
            if route.files.is_empty() {
                bail!("options.checkRoutes[{index}].files must not be empty");
            }
            if route.expect.is_none() && route.include.is_empty() && route.forbid.is_empty() {
                bail!(
                    "options.checkRoutes[{index}] must set at least one of expect, include, or forbid"
                );
            }
            reject_blank_entries(index, "files", &route.files)?;
            reject_blank_entries(index, "programs", &route.programs)?;
            if let Some(expect) = &route.expect {
                reject_blank_entries(index, "expect", expect)?;
            }
            reject_blank_entries(index, "include", &route.include)?;
            reject_blank_entries(index, "forbid", &route.forbid)?;
        }
        Ok(())
    }
}

fn reject_blank_entries(route_index: usize, field: &str, values: &[String]) -> Result<()> {
    for (entry_index, value) in values.iter().enumerate() {
        if value.trim().is_empty() {
            bail!("options.checkRoutes[{route_index}].{field}[{entry_index}] must not be blank");
        }
    }
    Ok(())
}
