//! The agent skills that ship with no-mistakes, readable through `no-mistakes skill`.
//!
//! `skills/<name>/SKILL.md` inside this crate is a generated copy of each skill under
//! `plugins/*/skills/` (`node scripts/skill-bundles.cjs --write`), so the text travels with the
//! published crate. `build.rs` lists the copies; nothing here reads the file system at runtime.
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

static SKILLS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/skill_table.rs"));

/// One skill's name and the one-line `description` from its frontmatter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillSummary {
    pub name: String,
    pub description: String,
}

/// Result of listing skills: `{ "skills": [{ "name", "description" }] }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillList {
    pub skills: Vec<SkillSummary>,
}

/// A skill's name, description, and full SKILL.md text (frontmatter included).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillDocument {
    pub name: String,
    pub description: String,
    pub text: String,
}

#[derive(Deserialize)]
struct Frontmatter {
    description: String,
}

/// Names of the bundled skills, sorted.
pub fn skill_names() -> Vec<&'static str> {
    SKILLS.iter().map(|(name, _)| *name).collect()
}

/// Every bundled skill with its description, sorted by name.
pub fn list_skills() -> Result<SkillList> {
    let skills = SKILLS
        .iter()
        .map(|(name, text)| {
            Ok(SkillSummary {
                name: (*name).to_string(),
                description: description(name, text)?,
            })
        })
        .collect::<Result<_>>()?;
    Ok(SkillList { skills })
}

/// The named skill's full SKILL.md text. An unknown name lists the valid names.
pub fn skill_document(name: &str) -> Result<SkillDocument> {
    let (name, text) = SKILLS
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .ok_or_else(|| unknown_skill(name))?;
    Ok(SkillDocument {
        name: (*name).to_string(),
        description: description(name, text)?,
        text: (*text).to_string(),
    })
}

fn unknown_skill(name: &str) -> anyhow::Error {
    anyhow!(
        "unknown skill `{name}`. A skill name is not a `check` rule id. Valid skills: {}",
        skill_names().join(", ")
    )
}

fn description(name: &str, text: &str) -> Result<String> {
    let frontmatter = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map(|(yaml, _)| yaml)
        .ok_or_else(|| anyhow!("skill `{name}` has no frontmatter"))?;
    let parsed: Frontmatter = serde_yaml::from_str(frontmatter)
        .map_err(|error| anyhow!("skill `{name}` frontmatter: {error}"))?;
    Ok(parsed.description)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
