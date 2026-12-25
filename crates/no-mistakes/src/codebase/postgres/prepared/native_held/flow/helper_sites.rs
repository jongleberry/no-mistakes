//! The external calls that a same-file helper makes.
use super::super::model::{CallIr, NativeLang, Site, SiteKind};
use super::handoff::judge;
use super::state::{HelperSummary, State};
use super::summary_calls::extend_unique;

/// Records them at the call. Only the requests of a helper are judged: its other calls stay.
pub(super) fn helper_sites(
    lang: NativeLang,
    call: &CallIr,
    summary: &HelperSummary,
    passes_held_pool: bool,
    st: &State,
    sites: &mut Vec<Site>,
) {
    let site = |modules: &[String], passes_held_pool| Site {
        lang,
        line: call.line,
        callee: call.callee.clone(),
        kind: SiteKind::External {
            modules: modules.to_vec(),
            passes_held_pool,
        },
    };
    let (requests, others) = (&summary.request_modules, &summary.other_modules);
    if requests.is_empty() {
        if !others.is_empty() {
            sites.push(site(others, passes_held_pool));
        }
        return;
    }
    if others.is_empty() {
        let mut judged = vec![site(requests, false)];
        judge(st, &mut judged, 0);
        if judged == [site(requests, false)] {
            sites.push(site(requests, passes_held_pool));
        } else {
            sites.append(&mut judged);
        }
        return;
    }
    let mut judged = vec![site(requests, false)];
    judge(st, &mut judged, 0);
    if judged == [site(requests, false)] {
        let mut all = requests.clone();
        extend_unique(&mut all, others);
        sites.push(site(&all, passes_held_pool));
    } else {
        sites.push(site(others, passes_held_pool));
        sites.append(&mut judged);
    }
}
