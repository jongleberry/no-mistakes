use super::super::scoped_callbacks::{self, SynchronousCallbacks};
use super::Lifetime;
use no_mistakes_ts_facts::extract::{ValueCall, ValueFlowFacts};

const ESCAPE: &str = "transaction handle escapes or may close outside the straight-line scope; keep the handle local and await commit or rollback directly";

pub(in super::super) fn collect_lifetimes<'a>(
    out: &mut Vec<Lifetime<'a>>,
    flow: &'a ValueFlowFacts,
    direct: Option<&ValueCall>,
    synchronous_callbacks: &SynchronousCallbacks,
) -> Result<(), &'static str> {
    let Some(handle) =
        direct.and_then(|call| flow.scoped_handles.starts.get(&(call.offset, call.end)))
    else {
        return Err("transaction handle initializer is not a direct begin call assigned to a single local binding; bind the imported call directly");
    };
    if handle.uncertain {
        return Err(ESCAPE);
    }
    let end = match handle.close {
        Some((_, end)) => end,
        None if handle.using => handle.scope_end,
        None if !handle.excluded.is_empty() => return Err(ESCAPE),
        None => return Err("transaction handle has no proven commit or rollback before this scope ends; await commit or rollback directly or use await using"),
    };
    let mut start = handle.after_begin;
    let mut excluded = handle.excluded.clone();
    scoped_callbacks::exclude_deferred_captures(handle, end, synchronous_callbacks, &mut excluded);
    let escaped = !excluded.is_empty();
    excluded.sort_unstable_by_key(|range| range.start);
    for range in excluded {
        let segment_end = range.start.min(end);
        if start < segment_end {
            out.push(Lifetime {
                owner: handle.owner,
                start,
                end: segment_end,
                method_calls: &handle.method_calls,
            });
        }
        start = start.max(range.end);
    }
    if start < end {
        out.push(Lifetime {
            owner: handle.owner,
            start,
            end,
            method_calls: &handle.method_calls,
        });
    }
    if escaped {
        return Err(ESCAPE);
    }
    Ok(())
}
