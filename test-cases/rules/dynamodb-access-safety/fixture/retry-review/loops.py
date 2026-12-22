import boto3
import time
import random

client = boto3.client("dynamodb")


def keepLinear(pending):
    for attempt in range(4):
        out = client.batch_write_item(RequestItems=pending)
        pending = out["UnprocessedItems"]
        if not pending:
            break
        time.sleep(50 * (attempt + 1))
    return pending


def loseLinear(pending):
    for attempt in range(4):
        out = client.batch_write_item(RequestItems=pending)
        pending = out["UnprocessedItems"]
        if not pending:
            break
        time.sleep(50 * (attempt + 1))


def keepScaled(pending):
    for attempt in range(4):
        out = client.batch_write_item(RequestItems=pending)
        pending = out["UnprocessedItems"]
        if not pending:
            break
        time.sleep(100 * 2 ** attempt)
    return pending


def loseScaled(pending):
    for attempt in range(4):
        out = client.batch_write_item(RequestItems=pending)
        pending = out["UnprocessedItems"]
        if not pending:
            break
        time.sleep(100 * 2 ** attempt)


def keepJitter(pending):
    for attempt in range(4):
        out = client.batch_write_item(RequestItems=pending)
        pending = out["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt + random.random() * 100)
    return pending


def loseJitter(pending):
    for attempt in range(4):
        out = client.batch_write_item(RequestItems=pending)
        pending = out["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt + random.random() * 100)


def keepNested(pending):
    if pending:
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    return pending


def loseNested(pending):
    if pending:
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)


def keepTry(pending):
    try:
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    except RuntimeError:
        raise
    return pending


def loseTry(pending):
    try:
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    except RuntimeError:
        raise
