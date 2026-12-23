//! Follows Playwright navigations through the code a spec really uses.
//!
//! [`collect`] lowers one parsed file to a small value graph. [`evaluate`]
//! starts at a spec and follows calls, imports, classes and fixtures through
//! those graphs, so `await settingsPage.open()` yields the URL that `open`
//! passes to `page.goto`. The evaluation ignores statement order and keeps one
//! abstract object for each class or literal. It can therefore link too much
//! within the code a spec reaches, but it never joins two specs.

mod evaluate;
mod ir;
mod lower;

pub use evaluate::{evaluate, NavigationModules, Navigations};
pub use ir::FileNavigation;
pub use lower::collect;
