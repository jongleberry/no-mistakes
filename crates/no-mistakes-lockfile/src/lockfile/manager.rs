#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageManager {
    Npm,
    Pnpm,
    Yarn,
    Bun,
    Poetry,
    Uv,
    Pipfile,
    Go,
    Cargo,
    Gemfile,
    Composer,
    Swift,
    Nuget,
}

impl PackageManager {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Npm => "npm",
            Self::Pnpm => "pnpm",
            Self::Yarn => "yarn",
            Self::Bun => "bun",
            Self::Poetry => "poetry",
            Self::Uv => "uv",
            Self::Pipfile => "pipfile",
            Self::Go => "go",
            Self::Cargo => "cargo",
            Self::Gemfile => "gemfile",
            Self::Composer => "composer",
            Self::Swift => "swift",
            Self::Nuget => "nuget",
        }
    }
}

pub const LOCKFILE_BASENAMES: &[&str] = &[
    "pnpm-lock.yaml",
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "bun.lock",
    "poetry.lock",
    "uv.lock",
    "Pipfile.lock",
    "go.mod",
    "Cargo.lock",
    "Gemfile.lock",
    "composer.lock",
    "Package.resolved",
    "packages.lock.json",
];

fn is_nuget_lockfile_basename(basename: &str) -> bool {
    if basename == "packages.lock.json" {
        return true;
    }
    basename
        .strip_prefix("packages.")
        .and_then(|suffix| suffix.strip_suffix(".lock.json"))
        .is_some_and(|variant| !variant.is_empty())
}

pub fn detect_manager(basename: &str) -> Option<PackageManager> {
    match basename {
        "package-lock.json" | "npm-shrinkwrap.json" => Some(PackageManager::Npm),
        "pnpm-lock.yaml" => Some(PackageManager::Pnpm),
        "yarn.lock" => Some(PackageManager::Yarn),
        "bun.lock" => Some(PackageManager::Bun),
        "poetry.lock" => Some(PackageManager::Poetry),
        "uv.lock" => Some(PackageManager::Uv),
        "Pipfile.lock" => Some(PackageManager::Pipfile),
        "go.mod" => Some(PackageManager::Go),
        "Cargo.lock" => Some(PackageManager::Cargo),
        "Gemfile.lock" => Some(PackageManager::Gemfile),
        "composer.lock" => Some(PackageManager::Composer),
        "Package.resolved" => Some(PackageManager::Swift),
        name if is_nuget_lockfile_basename(name) => Some(PackageManager::Nuget),
        _ => None,
    }
}

pub fn detect_planning_manager(basename: &str) -> Option<PackageManager> {
    detect_manager(basename).filter(|manager| {
        matches!(
            manager,
            PackageManager::Npm | PackageManager::Pnpm | PackageManager::Yarn | PackageManager::Bun
        )
    })
}

pub fn is_binary_lockfile(basename: &str) -> bool {
    basename == "bun.lockb"
}

pub fn binary_lockfile_warning(basename: &str) -> String {
    format!("`{basename}` is a binary lockfile and cannot be parsed for dependency changes")
}
