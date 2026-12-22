import time

import boto3

client = boto3.client("dynamodb")


def dropped(pending, fallback):
    try:
        if not pending:
            return
        for attempt in range(4):
            response = client.batch_write_item(RequestItems=pending)
            pending = response["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    except TimeoutError:
        return fallback(pending)
    return
    client.scan()


def returned(pending, fallback):
    try:
        if not pending:
            return
        for attempt in range(4):
            response = client.batch_write_item(RequestItems=pending)
            pending = response["UnprocessedItems"]
            if not pending:
                break
            time.sleep(2 ** attempt)
    except TimeoutError:
        return fallback(pending)
    return pending
    client.scan()
