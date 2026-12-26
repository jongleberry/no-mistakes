use super::{acquire, name, origins, pools, statement, BTreeMap, BTreeSet};
use syn::visit::Visit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LocalHelper {
    Acquires(usize),
    Safe,
    Unknown,
}

struct HasAwaitOrMacro(bool);

impl<'ast> Visit<'ast> for HasAwaitOrMacro {
    fn visit_expr_await(&mut self, _: &'ast syn::ExprAwait) {
        self.0 = true;
    }

    fn visit_macro(&mut self, _: &'ast syn::Macro) {
        self.0 = true;
    }
}

fn is_safe_local_helper(sig: &syn::Signature, block: &syn::Block) -> bool {
    if sig.asyncness.is_none() {
        return false;
    }
    let mut visitor = HasAwaitOrMacro(false);
    visitor.visit_block(block);
    !visitor.0
}

pub(super) fn passes_held_pool(
    call: &syn::ExprCall,
    params: &BTreeMap<String, usize>,
    held: &BTreeSet<usize>,
) -> bool {
    call.args
        .iter()
        .filter_map(name)
        .filter_map(|arg| params.get(&arg))
        .any(|pool| held.contains(pool))
}

fn helper_summary(
    sig: &syn::Signature,
    block: &syn::Block,
    origins: &origins::Origins,
) -> LocalHelper {
    let params = pools(sig, &origins.pools);
    if let Some(index) = block
        .stmts
        .first()
        .and_then(statement)
        .and_then(|(_, e)| acquire(e))
        .and_then(|p| params.get(&p))
    {
        LocalHelper::Acquires(*index)
    } else if is_safe_local_helper(sig, block) {
        LocalHelper::Safe
    } else {
        LocalHelper::Unknown
    }
}

pub(super) fn local_helpers(
    module: &super::functions::Module<'_>,
    origins: &origins::Origins,
) -> BTreeMap<String, LocalHelper> {
    let mut helpers = BTreeMap::new();
    for f in &module.free {
        helpers.insert(
            f.sig.ident.to_string(),
            helper_summary(&f.sig, &f.block, origins),
        );
    }
    let mut methods = BTreeMap::new();
    for (owner, method, inherent) in &module.methods {
        let key = format!("{owner}::{}", method.sig.ident);
        let summary = helper_summary(&method.sig, &method.block, origins);
        if *inherent {
            methods.insert(key, (true, summary));
        } else if let Some((existing_inherent, existing)) = methods.get_mut(&key) {
            if !*existing_inherent {
                *existing = LocalHelper::Unknown;
            }
        } else {
            methods.insert(key, (false, summary));
        }
    }
    helpers.extend(
        methods
            .into_iter()
            .map(|(name, (_, summary))| (name, summary)),
    );
    helpers
}
