pub use no_mistakes_ts_analysis::text::byte_offset_to_line;
pub use no_mistakes_rule_kernel::disable_comments::{
    has_disable_comment, has_disable_file_comment, has_disable_line_comment,
    matching_disable_directive, written_disable_directive, DisableDirective,
};
use no_mistakes_rule_kernel::disable_comments::{
    block_is_alone, disable_file_directive_line_at, listed_rules, named_rule, next_line_rule_part,
    scan_file_directives,
};

#[path = "disable_comments/index.rs"]
mod disable_comment_index;
pub(crate) use disable_comment_index::DisableCommentIndex;
use disable_comment_index::rule_reason;
pub(crate) use disable_comment_index::project_directive;

#[path = "disable_comments/directives.rs"]
mod directives;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
use directives::{has_disable_line_comment_tracking, matching_disable_directive_tracking};

#[path = "disable_comments/inventory.rs"]
mod directive_inventory;
#[doc(hidden)]
pub use directive_inventory::{disable_directives, NamedDisableDirective};

use directive_inventory::text_directives;

#[path = "disable_comments/host/mod.rs"]
mod host;
#[doc(hidden)]
pub use host::{
    covering as covering_host_directive, javascript_directives, HostDirective,
};
pub(crate) use host::{
    comment_directives, host_directives, host_role, matching as matching_host_directive,
    HostRole, Misplacement,
};

use no_mistakes_ts_analysis::comment_parser::line_comment_and_block_bodies;
#[path = "disable_comments/host_comments.rs"]
mod host_comments;
#[doc(hidden)]
pub use host_comments::host_comments_for_path;
