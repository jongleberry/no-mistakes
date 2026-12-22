import boto3
import time

MAX_ATTEMPTS = 4
client = boto3.client("dynamodb")


def submit(pending):
    response = client.batch_write_item(RequestItems=pending)
    if response.get("UnprocessedItems"):
        raise RuntimeError("delivery incomplete")


def submit_groups(groups):
    for group in groups:
        response = client.batch_write_item(RequestItems=group)
        if response["UnprocessedItems"]:
            return response["UnprocessedItems"]


def unchecked(groups):
    for group in groups:
        client.batch_write_item(RequestItems=group)


def audit(pending, record):
    response = client.batch_write_item(RequestItems=pending)
    record(response)


def drain(pending):
    for attempt in range(MAX_ATTEMPTS):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            return
        time.sleep(1)
    raise RuntimeError("delivery incomplete")


def configured(pending, limit):
    for attempt in range(limit):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    return pending


def forward(groups):
    for group in groups:
        response = client.batch_write_item(RequestItems=group)
        return response


def drop(pending):
    response = client.batch_write_item(RequestItems=pending)
    return None


def verify(pending):
    response = client.batch_get_item(RequestItems=pending)
    if len(response.get("UnprocessedKeys", {})) > 0:
        raise RuntimeError("missing keys")
    return response["Responses"]


def notify(pending, notify_failure):
    response = client.batch_write_item(RequestItems=pending)
    if response.get("UnprocessedItems"):
        notify_failure(response)


def relay(pending):
    response = client.batch_write_item(RequestItems=pending)
    return response.get("UnprocessedItems", {})
