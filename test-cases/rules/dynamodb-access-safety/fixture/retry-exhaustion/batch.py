import boto3
import time
import random

client = boto3.client("dynamodb")

def dropped(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt)
    return

def returned(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt)
    return pending

def unknownDelay(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(delay)
    return pending

def lateReturn(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt + random.random())
    completed = True
    return pending

def checked(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt)
    completed = True
    if pending:
        raise RuntimeError("incomplete")

def otherCounter(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** delay)
    return pending

def opaque(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt)
    deliver(pending)

def unknownJitter(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt + delay)
    return pending

def fallthrough(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt)

def forward(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt)
    completed = True
    return response

def forwardSubset(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt)
    completed = True
    return response["UnprocessedItems"]

def checkResponse(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt)
    completed = True
    if response["UnprocessedItems"]:
        raise RuntimeError("incomplete")

def opaqueReturn(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt)
    return deliver(response)

def jitterFunction(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt + delay())
    return pending

def zeroStart(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(attempt * 2)
    return pending

def loopElse(pending, delay):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt)
    else:
        deliver(pending)


def mixedJitter(pending, custom):
    import random as jitter
    if custom:
        jitter = custom
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt + jitter.random())
    return pending


def importedJitter(pending, custom):
    import random as jitter
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(2 ** attempt + jitter.random())
    return pending
