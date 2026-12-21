import boto3
from celery import shared_task
from django.db.transaction import atomic


@shared_task
def send_receipt():
    return None


def traversal_reported(cond, value, exc_cls, items):
    client = boto3.client("dynamodb")
    assert client.scan(TableName="orders")
    assert cond, client.scan(TableName="orders")
    if cond:
        raise RuntimeError(client.scan(TableName="orders"))
    if cond:
        raise RuntimeError("boom") from client.scan(TableName="orders")
    match value:
        case x if client.scan(TableName="orders"):
            pass

    def def_default(snap=client.scan(TableName="orders")):
        return snap

    fn = lambda snap=client.scan(TableName="orders"): snap

    class Child(client.scan(TableName="orders")):
        pass

    bucket = {}
    bucket[client.scan(TableName="orders")] = 1
    del bucket[client.scan(TableName="orders")]
    try:
        pass
    except (exc_cls, client.scan(TableName="orders")):
        pass

    with atomic():
        assert send_receipt.delay()
        assert cond, send_receipt.delay()
        if cond:
            raise RuntimeError(send_receipt.delay())
        if cond:
            raise RuntimeError("boom") from send_receipt.delay()
        match value:
            case x if send_receipt.delay():
                pass

        def inner_default(snap=send_receipt.delay()):
            return snap

        deferred_default = lambda snap=send_receipt.delay(): snap

        class TxChild(send_receipt.delay()):
            pass

        class TxBody:
            x = send_receipt.delay()

        bucket[send_receipt.delay()] = 1
        del bucket[send_receipt.delay()]
        try:
            pass
        except (exc_cls, send_receipt.delay()):
            pass
        _ = [send_receipt.delay() for _ in items]


def traversal_clean(cond, value, items):
    client = boto3.client("dynamodb")
    assert cond, "ok"
    match value:
        case client if client.scan():
            pass
    _ = lambda client: client.scan()
    type LazyAlias = client.scan()

    with atomic():
        assert cond, "ok"
        match value:
            case send_receipt if send_receipt.delay():
                pass
        _ = [send_receipt.delay() for send_receipt in items]
        type LazyTxAlias = send_receipt.delay()
        _ = lambda: send_receipt.delay()
