import boto3
import itertools
from itertools import chain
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


class Writer:
    def __init__(self, logger):
        self.logger = logger

    def lose_logger_method(self, chunks):
        for chunk in chunks:
            pending = chunk
            for attempt in range(4):
                out = client.batch_write_item(RequestItems=pending)
                pending = out["UnprocessedItems"]
                if not pending:
                    break
                time.sleep(2 ** attempt)
            if pending:
                self.logger.warning("left %s", pending)

    def lose_loop_logs_each_item(self, chunks):
        for chunk in chunks:
            pending = chunk
            for attempt in range(4):
                out = client.batch_write_item(RequestItems=pending)
                pending = out["UnprocessedItems"]
                if not pending:
                    break
                time.sleep(2 ** attempt)
            for table, items in pending.items():
                self.logger.info("left %s: %d", table, len(items))


def lose_len_counter(chunks):
    total = 0
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        total += len(pending)
    return total


def keep_collect_aug_assign(chunks):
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
            leftovers += [pending]
    return leftovers


def keep_collect_dict_merge(chunks):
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
            failed |= pending
    return failed


def keep_merge_aug_add(chunks):
    pending = []
    for chunk in chunks:
        pending += chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_merge_extend(chunks):
    pending = []
    for chunk in chunks:
        pending.extend(chunk)
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_merge_dict_unpack(chunks):
    pending = {}
    for chunk in chunks:
        pending = {**pending, **chunk}
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_conditional_write(chunks):
    pending = {}
    for chunk in chunks:
        if not pending:
            pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def keep_collect_gen_comp(chunks):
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
            failed.extend(r["PutRequest"]["Item"] for r in pending["posts"])
    return failed


def keep_collect_list_comp(chunks):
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
            failed.extend([r for r in pending["posts"]])
    return failed


def keep_collect_aug_comp(chunks):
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
            failed += [r for r in pending]
    return failed


def keep_collect_dict_comp(chunks):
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
            failed.update({k: v for k, v in pending.items()})
    return failed


def keep_collect_chain(chunks):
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
            failed.extend(itertools.chain.from_iterable(pending.values()))
    return failed


def lose_filtered_comp(chunks):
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
            failed.extend([r for r in pending if r])
    return failed


def lose_len_comp(chunks):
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
            failed.extend([len(r) for r in pending])
    return failed


def keep_collect_starred_and_tuple(chunks):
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
            failed = [*failed, *pending["posts"]]
    return failed


def keep_collect_tuple_entry(chunks):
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
            failed.append((chunk, pending))
    return failed


def keep_collect_dict_unpack_and_binop(chunks):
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


def keep_collect_binop_add(chunks):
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


def keep_collect_binop_or(chunks):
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
            failed = failed | pending
    return failed


def keep_collect_get_copy_and_containers(chunks):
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
            failed.extend(pending.get("posts", []))
    return failed


def keep_collect_copy_and_chain_direct(chunks):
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
            failed.extend(chain.from_iterable(pending.copy().values()))
    return failed


def keep_collect_list_dict_tuple_calls(chunks):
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
            failed.append(dict(tuple(list(pending.items()))))
    return failed


def lose_dict_comp_len(chunks):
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
            failed.update({k: len(v) for k, v in pending.items()})
    return failed


def lose_unrelated_call_extend(chunks):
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
            failed.extend(summarize(pending))
    return failed
