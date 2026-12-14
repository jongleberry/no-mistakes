mod other;
mod postgres_and_ci;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleGroup {
    Csharp,
    Docs,
    Dynamodb,
    GithubActions,
    Http,
    Nextjs,
    Packages,
    Playwright,
    Postgres,
    Queues,
    React,
    Repository,
    Rust,
    Shell,
    Swift,
    Terraform,
    Testing,
    Typescript,
}

impl RuleGroup {
    pub const ALL: &'static [Self] = &[
        Self::Csharp,
        Self::Docs,
        Self::Dynamodb,
        Self::GithubActions,
        Self::Http,
        Self::Nextjs,
        Self::Packages,
        Self::Playwright,
        Self::Postgres,
        Self::Queues,
        Self::React,
        Self::Repository,
        Self::Rust,
        Self::Shell,
        Self::Swift,
        Self::Terraform,
        Self::Testing,
        Self::Typescript,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Csharp => "csharp",
            Self::Docs => "docs",
            Self::Dynamodb => "dynamodb",
            Self::GithubActions => "github-actions",
            Self::Http => "http",
            Self::Nextjs => "nextjs",
            Self::Packages => "packages",
            Self::Playwright => "playwright",
            Self::Postgres => "postgres",
            Self::Queues => "queues",
            Self::React => "react",
            Self::Repository => "repository",
            Self::Rust => "rust",
            Self::Shell => "shell",
            Self::Swift => "swift",
            Self::Terraform => "terraform",
            Self::Testing => "testing",
            Self::Typescript => "typescript",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|group| group.as_str() == name)
    }
}

pub fn rule_group(rule_id: &str) -> Option<RuleGroup> {
    all_group_entries()
        .find(|(_, rules)| rules.contains(&rule_id))
        .map(|(group, _)| *group)
}

pub fn rules_in_group(group: RuleGroup) -> &'static [&'static str] {
    all_group_entries()
        .find(|(entry_group, _)| *entry_group == group)
        .map_or(&[], |(_, rules)| *rules)
}

fn all_group_entries() -> impl Iterator<Item = &'static (RuleGroup, &'static [&'static str])> {
    postgres_and_ci::GROUPS.iter().chain(other::groups().iter())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleRequirement {
    SchemaCatalogPath,
}

impl RuleRequirement {
    pub const ALL: &'static [Self] = &[Self::SchemaCatalogPath];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SchemaCatalogPath => "schemaCatalogPath",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "schemaCatalogPath" => Some(Self::SchemaCatalogPath),
            _ => None,
        }
    }
}

pub fn rule_requirements(rule_id: &str) -> &'static [RuleRequirement] {
    if crate::codebase::postgres::SCHEMA_CATALOG_RULE_IDS.contains(&rule_id) {
        &[RuleRequirement::SchemaCatalogPath]
    } else {
        &[]
    }
}
