import boto3
import time

client = boto3.client("dynamodb")

def drain(pending):
    for attempt in range(4):
        response = client.batch_get_item(RequestItems=pending)
        pending = response.get("UnprocessedKeys", {})
        if not pending:
            break
        time.sleep(0.25)
    return pending

def unsafe(pending, skip):
    client.batch_write_item(RequestItems=pending)
    for attempt in range(3):
        response = client.batch_write_item(RequestItems=pending)
        time.sleep(1)
    while pending:
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        time.sleep(1)
    for attempt in range(3):
        response = client.batch_get_item(RequestItems=pending)
        pending = response["UnprocessedKeys"]
        if skip:
            continue
        time.sleep(1)
    for attempt in range(3):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]

def forward(pending):
    result = client.batch_write_item(RequestItems=pending)
    return result["UnprocessedItems"]

def changed(pending, original):
    for attempt in range(3):
        result = client.batch_write_item(RequestItems=pending)
        pending = result.get("UnprocessedItems")
        pending = original
        time.sleep(1)
    for attempt in range(3):
        result = client.batch_get_item(RequestItems=pending)
        pending = result["UnprocessedItems"]
        time.sleep(1)

def pass_keys(pending):
    return client.batch_get_item(RequestItems=pending)["UnprocessedKeys"]

def pass_writes(pending):
    return client.batch_write_item(RequestItems=pending).get("UnprocessedItems", {})
