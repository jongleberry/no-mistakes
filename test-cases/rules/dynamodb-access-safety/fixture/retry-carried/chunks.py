import boto3
import copy
import itertools
import sys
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


def lose_first_only(chunks):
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
    return first


def opaque_first_or_log(chunks):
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
                audit(pending)
    return first


def lose_last_field(chunks):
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
            last = pending["t"]


def lose_last_get(chunks):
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
            last = pending.get("t", {})


def lose_last_copy_module(chunks):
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
            last = copy.copy(pending)


def keep_last_while_after(chunks):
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
    while last:
        last = drain(last)


def keep_last_elif_after(chunks):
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
    if not chunks:
        pass
    elif last:
        raise RuntimeError(last)


def keep_last_conditional_after(chunks):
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
    return "failed" if last else "ok"


def keep_last_then_exit(chunks):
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
            sys.exit(1)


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


def opaque_while_merge(chunks):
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


def keep_keyed_merge(chunks):
    pending = {}
    for chunk in chunks:
        merged = {}
        merged["t"] = pending
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_loop_else(chunks):
    pending = {}
    for chunk in chunks:
        merged = list(chunk)
        for item in pending:
            merged.append(item)
        else:
            audit()
        pending = merged
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_queue(queue):
    while queue:
        rest = queue[25:]
        pending = {"t": queue[:25]}
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        queue = rest + pending.get("t", [])


def keep_queue_only(queue):
    while queue:
        rest = queue[25:]
        pending = {"t": queue[:25]}
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        queue = pending.get("t", [])
