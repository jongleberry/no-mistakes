import boto3
import logging
import time

client = boto3.client("dynamodb")


def keep_collect(chunks):
    leftovers = []
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            leftovers.append(pending)
    return leftovers


def lose_fallthrough(chunks):
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)


def keep_collect_dict(chunks):
    failed = {}
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        for table, items in pending.items():
            failed.setdefault(table, []).extend(items)
    return failed


def lose_while(chunks):
    idx = 0
    while idx < len(chunks):
        pending = chunks[idx]
        idx += 1
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)


def keep_return(chunks):
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            return pending
    return None


def lose_continue(chunks):
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            continue


def keep_empty_continue_fail(chunks):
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
        raise RuntimeError("exhausted")


def lose_empty_continue_fallthrough(chunks):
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


def keep_break(chunks):
    pending = {}
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            break
    return pending


def lose_break(chunks):
    pending = {}
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            break
    return None


def lose_fallthrough_with_return(chunks):
    pending = {}
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_carry_outer(pending):
    for _ in range(3):
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def lose_carry_outer(pending):
    for _ in range(3):
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return None


def keep_try_finally_break(chunks):
    pending = {}
    for chunk in chunks:
        pending = chunk
        try:
            for attempt in range(4):
                out = client.batch_write_item(RequestItems=pending)
                pending = out["UnprocessedItems"]
                if not pending:
                    break
                time.sleep(2 ** attempt)
            if pending:
                break
        finally:
            logging.info("chunk done")
    return pending


def lose_try_finally_break(chunks):
    pending = {}
    for chunk in chunks:
        pending = chunk
        try:
            for attempt in range(4):
                out = client.batch_write_item(RequestItems=pending)
                pending = out["UnprocessedItems"]
                if not pending:
                    break
                time.sleep(2 ** attempt)
            if pending:
                break
        finally:
            logging.info("chunk done")
    return None


def opaque_in_loop(chunks):
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        deliver(pending)


def local_collect_in_loop(chunks):
    for chunk in chunks:
        local = []
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        local.append(pending)
