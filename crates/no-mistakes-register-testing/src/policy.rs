use no_mistakes_core::codebase::rules::rule_set::{PolicySourceAccess, VitestProjectPolicyRule};
use no_mistakes_rules_testing::vitest_project_policy::{
    self as project_policy, PolicySourceParser,
};
use oxc_ast::ast::Program;
use std::path::Path;
use std::sync::Arc;

struct PolicyAccessAdapter<'a>(&'a dyn PolicySourceAccess);

impl PolicySourceParser for PolicyAccessAdapter<'_> {
    fn read_lossy(&self, path: &Path) -> Option<Arc<str>> {
        self.0.read_lossy(path)
    }

    fn read_strict(&self, path: &Path) -> Option<Arc<str>> {
        self.0.read_strict(path)
    }

    fn with_parsed_program<R>(
        &self,
        path: &Path,
        source: Arc<str>,
        f: impl FnOnce(&Program<'_>, &str) -> R,
    ) -> Option<R> {
        let mut callback = Some(f);
        let mut output = None;
        let ok = self
            .0
            .with_parsed_program_raw(path, source, &mut |program, text| {
                if let Some(callback) = callback.take() {
                    output = Some(callback(program, text));
                }
            });
        ok.then_some(output).flatten()
    }
}

pub(super) const RULE: VitestProjectPolicyRule = VitestProjectPolicyRule {
    evaluate_application: |root, rule, path, allowed, declaration_paths, access| {
        let opts: project_policy::Options = rule.try_rule_options()?;
        let parser = PolicyAccessAdapter(access);
        Ok(project_policy::evaluate_application(
            root,
            &opts,
            path,
            allowed,
            declaration_paths,
            &parser,
        ))
    },
};
