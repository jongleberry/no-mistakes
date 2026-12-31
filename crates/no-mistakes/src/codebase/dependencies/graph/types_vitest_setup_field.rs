/// The Vitest or Jest configuration field that declared a setup dependency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VitestSetupField {
    SetupFiles,
    GlobalSetup,
    SetupFilesAfterEnv,
    GlobalTeardown,
    Runner,
    Environment,
    SnapshotEnvironment,
    #[serde(rename = "poolOptions.workers")]
    PoolOptionsWorkers,
    #[serde(rename = "cloudflareTest")]
    CloudflareTest,
}

impl VitestSetupField {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SetupFiles => "setupFiles",
            Self::GlobalSetup => "globalSetup",
            Self::SetupFilesAfterEnv => "setupFilesAfterEnv",
            Self::Runner => "runner",
            Self::Environment => "environment",
            Self::SnapshotEnvironment => "snapshotEnvironment",
            Self::GlobalTeardown => "globalTeardown",
            Self::PoolOptionsWorkers => "poolOptions.workers",
            Self::CloudflareTest => "cloudflareTest",
        }
    }
}
