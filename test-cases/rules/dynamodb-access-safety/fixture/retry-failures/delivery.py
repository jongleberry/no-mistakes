import sys
import time
from contextlib import nullcontext

import boto3

client = boto3.client("dynamodb")


def keepRaise(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    raise RuntimeError("items remain")


def loseRaise(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    return True


def keepExit(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    sys.exit(1)


def loseExit(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    return True


def keepGuard(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    if pending:
        raise RuntimeError("items remain")


def loseGuard(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    if pending:
        return True


def keepGuardExit(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    if pending:
        sys.exit(1)


def loseGuardExit(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    if pending:
        return True


def keepWith(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    with nullcontext():
        raise RuntimeError("items remain")


def loseWith(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    with nullcontext():
        return True


def keepWithExit(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    with nullcontext():
        sys.exit(1)


def loseWithExit(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    with nullcontext():
        return True


def keepTry(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    try:
        raise RuntimeError("items remain")
    finally:
        audit()


def loseTry(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    try:
        return True
    finally:
        audit()


def keepMatch(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    match status:
        case _:
            raise RuntimeError("items remain")


def loseMatch(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    match status:
        case _:
            return True


def keepCaught(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    try:
        raise
    except RuntimeError:
        raise RuntimeError("items remain")


def loseCaught(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    try:
        raise RuntimeError("items remain")
    except RuntimeError:
        return True


def keepOuter(pending, status):
    try:
        for attempt in range(4):
            response = client.batch_write_item(RequestItems=pending)
            pending = response["UnprocessedItems"]
            if not pending:
                break
            time.sleep(1)
        raise RuntimeError("items remain")
    except Exception:
        raise RuntimeError("items remain")


def loseOuter(pending, status):
    try:
        for attempt in range(4):
            response = client.batch_write_item(RequestItems=pending)
            pending = response["UnprocessedItems"]
            if not pending:
                break
            time.sleep(1)
        raise RuntimeError("items remain")
    except Exception:
        return True


def keepDeep(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    try:
        with nullcontext():
            match status:
                case _:
                    raise RuntimeError("items remain")
    except ValueError:
        return True


def loseDeep(pending, status):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    try:
        with nullcontext():
            match status:
                case _:
                    raise RuntimeError("items remain")
    except RuntimeError:
        return True


def keepSystemExit(pending):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    try:
        sys.exit(1)
    except Exception:
        return True


def loseSystemExit(pending):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    try:
        sys.exit(1)
    except (RuntimeError, SystemExit):
        return True
