import boto3
import itertools
import threading
import time

client = boto3.client("dynamodb")
lock = threading.Lock()


def lose_last(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending


def lose_last_unguarded(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        last = pending


def lose_last_returned(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending
    return last


def lose_last_copy(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = dict(pending)
    return last


def lose_last_after_continue(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if not pending:
            continue
        last = pending


def lose_last_conditional_break(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending
            if full():
                break
    return last


def lose_last_unguarded_check(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        last = pending
    if last:
        raise RuntimeError("exhausted")


def opaque_last_length(chunks):
    last = None
    count = 0
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending
        count += len(last)
    return count


def lose_last_in_try(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            try:
                last = pending
            finally:
                audit()


def lose_last_return_wrapped_check(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending
    if last:
        return last
    return None


def keep_concat(chunks):
    failed = []
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            failed = failed + [pending]
    return failed


def keep_spread(chunks):
    failed = {}
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            failed = {**failed, **pending}
    return failed


def keep_chain(chunks):
    failed = []
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            failed = list(itertools.chain(failed, pending.values()))
    return failed


def opaque_through_temp(chunks):
    failed = []
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            merged = failed + [pending]
            failed = merged
    return failed


def keep_last_then_break(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending
            break
    return last


def keep_last_then_raise(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending
            raise RuntimeError(last)


def keep_last_then_return(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending
            return None


def keep_last_checked_after(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending
    if last is not None:
        raise RuntimeError("exhausted")


def keep_last_truthy_after(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending
    if last:
        raise RuntimeError(last)


def keep_last_appended(chunks):
    last = None
    saved = []
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending
            saved.append(last)
    return saved


def keep_slot_into_next_chunk(chunks):
    carry = {}
    for chunk in chunks:
        pending = {**carry, **chunk}
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        carry = pending
    return carry


def lose_slot_into_next_chunk(chunks):
    carry = {}
    for chunk in chunks:
        pending = {**carry, **chunk}
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        carry = pending


def opaque_slot_read_first(chunks):
    last = None
    for chunk in chunks:
        audit(last)
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending


def keep_first_or_update(chunks):
    first = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            if first is None:
                first = pending
            else:
                first.update(pending)
    return first


def opaque_first_only(chunks):
    first = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending and first is None:
            first = pending
    return first


def opaque_last_logged(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = pending
            audit(last)


def opaque_element_only(chunks):
    newest = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        for item in pending:
            newest = item
    return newest


def keep_keyed(chunks):
    failed = {}
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            failed[len(failed)] = pending
    return failed


def keep_field_untracked(chunks):
    result = Result()
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            result.last = pending
    return result.last


def lose_last_chained(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = newest = pending


def lose_last_from_response(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = out["UnprocessedItems"]


def opaque_last_annotated(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last: dict = pending


def opaque_last_wrapped(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last = wrap(pending)


def opaque_last_tuple_target(chunks):
    last = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last, flag = pending, True


def keep_snapshot_of_carried(chunks):
    pending = {}
    last = None
    for chunk in chunks:
        pending = {**pending, **chunk}
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        last = pending
    return pending


def keep_merged_temp(chunks):
    pending = {}
    for chunk in chunks:
        merged = {**pending, **chunk}
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_two_temps(chunks):
    pending = {}
    for chunk in chunks:
        first = dict(pending)
        second = first
        pending = second
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_binop_temp(chunks):
    pending = {}
    for chunk in chunks:
        merged = chunk + pending
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_update_temp(chunks):
    pending = {}
    for chunk in chunks:
        merged = dict(chunk)
        merged.update(pending)
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_append_loop(chunks):
    pending = {}
    for chunk in chunks:
        merged = []
        for item in pending:
            merged.append(item)
        for item in chunk:
            merged.append(item)
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_extend_tuple(chunks):
    pending = {}
    for chunk in chunks:
        merged, size = list(chunk), 25
        merged.extend(pending)
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_augmented(chunks):
    pending = {}
    for chunk in chunks:
        merged = list(chunk)
        merged += pending
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_conditional_merge(chunks):
    pending = {}
    for chunk in chunks:
        merged = chunk
        if pending:
            merged = {**pending, **chunk}
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_with_block(chunks):
    pending = {}
    for chunk in chunks:
        with lock:
            merged = {**pending, **chunk}
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def opaque_helper_merge(chunks):
    pending = {}
    for chunk in chunks:
        merged = combine(pending, chunk)
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def opaque_filtered_comprehension(chunks):
    pending = {}
    for chunk in chunks:
        merged = {k: v for k, v in pending.items() if v}
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def lose_helper_mutates(chunks):
    pending = {}
    for chunk in chunks:
        merge_into(chunk, pending)
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_annotated_temp(chunks):
    pending = {}
    for chunk in chunks:
        merged: dict = {**pending, **chunk}
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_while_merge(chunks):
    pending = {}
    for chunk in chunks:
        merged = list(chunk)
        while pending:
            merged.append(pending.pop())
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_try_merge(chunks):
    pending = {}
    for chunk in chunks:
        merged = chunk
        try:
            merged = {**pending, **chunk}
        except KeyError:
            audit()
        else:
            audit()
        finally:
            audit()
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_match_merge(chunks):
    pending = {}
    for chunk in chunks:
        merged = chunk
        match len(chunk):
            case 0:
                merged = pending
            case _:
                merged = {**pending, **chunk}
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_elif_merge(chunks):
    pending = {}
    for chunk in chunks:
        merged = chunk
        if not chunk:
            merged = chunk
        elif pending:
            merged = {**pending, **chunk}
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def lose_count_only(chunks):
    pending = {}
    for chunk in chunks:
        size = len(pending)
        pending = chunk[:size]
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def lose_temp_overwritten(chunks):
    pending = {}
    for chunk in chunks:
        merged = dict(pending)
        merged = dict(chunk)
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending
