#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Runner {
    Bun,
    Global,
    Jest,
    Node,
    Playwright,
    Vitest,
}

impl Runner {
    pub fn from_module(source: &str) -> Option<Self> {
        Some(match source {
            "bun:test" => Self::Bun,
            "node:test" => Self::Node,
            "vitest" => Self::Vitest,
            "@jest/globals" => Self::Jest,
            "@playwright/test" => Self::Playwright,
            _ => return None,
        })
    }
}
