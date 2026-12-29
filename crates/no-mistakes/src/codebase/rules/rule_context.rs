use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::rule_context as kernel;

#[doc(hidden)]
pub type PreparedRuleContext<'a> =
    kernel::PreparedRuleContext<'a, NoMistakesConfig, SourceStore, CheckFactMap>;
