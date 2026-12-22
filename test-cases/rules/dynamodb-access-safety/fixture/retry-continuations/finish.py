import boto3
import time
import logging

client = boto3.client("dynamodb")

BASE_MS = 100


def loseLiteral(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    return True


def keepLiteral(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    return pending


def loseContainer(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    return {}


def keepContainer(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    return pending


def loseVariable(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    status = "ok"
    return status


def keepVariable(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    status = "ok"
    logging.info(status)
    return pending


def loseLog(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    logging.info("done")


def keepLog(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    logging.info("done")
    return pending


def loseBranch(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    if verbose:
        logging.info("done")


def keepBranch(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    if verbose:
        logging.info("done")
    return pending


def loseConstant(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(BASE_MS * 2 ** attempt)
    return


def keepConstant(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(BASE_MS * 2 ** attempt)
    return pending


def loseCall(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    count = len([])
    return str(count)


def keepCall(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    count = len([])
    logging.info(count)
    return pending


def loseSplit(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    if verbose:
        return True
    return pending


def keepSplit(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    if verbose:
        raise RuntimeError("failed")
    return pending


def delegate(pending, verbose=False):
    for attempt in range(4):
        response = client.batch_write_item(RequestItems=pending)
        pending = response["UnprocessedItems"]
        if not pending:
            break
        time.sleep(1)
    rest = pending
    return deliver(rest)


def captured(pending):
    def send():
        nonlocal pending
        for attempt in range(4):
            response = client.batch_write_item(RequestItems=pending)
            pending = response["UnprocessedItems"]
            if not pending:
                break
            time.sleep(1)
        return None
    send()
    return pending
