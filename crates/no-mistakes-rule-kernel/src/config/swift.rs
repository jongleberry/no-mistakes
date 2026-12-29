use std::path::{Path, PathBuf};

/// Parsed Swift toolchain version (`MAJOR`, `MAJOR.MINOR`, or `MAJOR.MINOR.PATCH`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SwiftToolchainVersion {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl SwiftToolchainVersion {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let mut parts = raw.split('.');
        let major = parse_component(parts.next(), raw)?;
        let minor = match parts.next() {
            Some(part) => parse_component(Some(part), raw)?,
            None => 0,
        };
        let patch = match parts.next() {
            Some(part) => parse_component(Some(part), raw)?,
            None => 0,
        };
        if parts.next().is_some() {
            return Err(invalid_version_message(raw));
        }
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    /// SwiftPM version-specific manifest lookup order for this toolchain:
    /// `Package@swift-M.m.p.swift`, `Package@swift-M.m.swift`, `Package@swift-M.swift`,
    /// then `Package.swift`.
    pub fn manifest_candidates(self, package_root: &Path) -> [PathBuf; 4] {
        [
            package_root.join(format!(
                "Package@swift-{}.{}.{}.swift",
                self.major, self.minor, self.patch
            )),
            package_root.join(format!("Package@swift-{}.{}.swift", self.major, self.minor)),
            package_root.join(format!("Package@swift-{}.swift", self.major)),
            package_root.join("Package.swift"),
        ]
    }
}

fn parse_component(part: Option<&str>, raw: &str) -> Result<u64, String> {
    let Some(part) = part else {
        return Err(invalid_version_message(raw));
    };
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid_version_message(raw));
    }
    part.parse::<u64>()
        .map_err(|_| invalid_version_message(raw))
}

fn invalid_version_message(raw: &str) -> String {
    format!(
        "tests.swift.toolchainVersion must be a Swift version like \"5.10\", \"6.0\", or \"6.0.1\" (got \"{raw}\")"
    )
}
