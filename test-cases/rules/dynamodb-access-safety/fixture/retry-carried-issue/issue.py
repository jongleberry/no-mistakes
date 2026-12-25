import boto3
import time

client = boto3.client("dynamodb")


def overwritten(chunks):
    last_failed = None
    for chunk in chunks:
        pending = chunk
        for attempt in range(4):
            out = client.batch_write_item(RequestItems=pending)
            pending = out["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
        if pending:
            last_failed = pending


def merged_through_temporary(chunks):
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
