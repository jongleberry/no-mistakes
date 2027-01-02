//! Follows Playwright navigations through the code a spec really uses.
//!
//! [`collect`] lowers one parsed file to a small value graph. [`evaluate`]
//! starts at a spec and follows calls, imports, classes and fixtures through
//! those graphs, so `await settingsPage.open()` yields the URL that `open`
//! passes to `page.goto`. The evaluation ignores statement order. It keeps one
//! abstract object for each `new` expression, told apart by the object whose code
//! runs it, and one for each object or array literal. Objects that a loop or a
//! function creates share one, and so do nested ones above a limit. It can
//! therefore link too much within the code a spec reaches, but it never joins two
//! specs.

mod evaluate;
mod ir;
mod lower;

pub use evaluate::{
    evaluate, evaluate_with_bases, prepare_shared_bases, BaseSnapshots, NavigationModules,
    Navigations, FUNCTION_LIMIT,
};
pub use ir::FileNavigation;
pub use lower::collect;
