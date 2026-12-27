from django.db import transaction
from .tasks import send_receipt


def schedule(items):
    for item in items:
        yield send_receipt.delay(item)


def submit(items, consume):
    pending = (send_receipt.delay(i) for i in items)
    with transaction.atomic():
        discarded = (send_receipt.delay(i) for i in items)
        schedule(items)
        list(send_receipt.delay(i) for i in items)
        any(send_receipt.delay(i) for i in items)
        sum(send_receipt.delay(i) for i in items)
        "".join(send_receipt.delay(i) for i in items)
        for value in (send_receipt.delay(i) for i in items):
            print(value)
        list(pending)
        list(schedule(items))
        later = schedule(items)
        for value in later:
            print(value)
        consume(send_receipt.delay(i) for i in items)
        consume(schedule(items))
        list(i for i in send_receipt.delay(1))
    list(discarded)


def local(items):
    def deferred():
        yield send_receipt.delay(items[0])

    with transaction.atomic():
        deferred()
        list(deferred())


def via_iter(items):
    with transaction.atomic():
        iter(send_receipt.delay(i) for i in items)
        list(iter(send_receipt.delay(i) for i in items))
