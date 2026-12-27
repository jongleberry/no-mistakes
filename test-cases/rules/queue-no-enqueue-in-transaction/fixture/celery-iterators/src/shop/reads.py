from django.db import transaction
from .tasks import send_receipt
import shop.tasks as tasks


def submit():
    def leaf():
        pass

    def group():
        leaf()
        leaf()
        leaf()
        leaf()

    def batch():
        group()
        group()
        group()
        group()

    def chunk():
        batch()
        batch()
        batch()
        batch()

    def page():
        chunk()
        chunk()
        chunk()
        chunk()

    with transaction.atomic():
        send_receipt.delay(1)
        page()
        page()
        page()
        page()


def references():
    def inspect():
        transaction.on_commit(send_receipt.delay)
        logger.info(send_receipt.name)
        logger.info(tasks.QUEUE)
        register(callback=send_receipt.options["callback"])
        register(tasks.routes["queue"])
        register(name=tasks.QUEUE)

    inspect()
    with transaction.atomic():
        send_receipt.delay()
        tasks.send_receipt.delay()


def alias():
    def inspect():
        h = send_receipt
        register(h)

    inspect()
    with transaction.atomic():
        send_receipt.delay()


def operands():
    def inspect():
        for item in send_receipt.name:
            pass
        [item for item in tasks.QUEUE]
        [*send_receipt.name]
        "x" in tasks.QUEUE

        def relay():
            yield from send_receipt.name

        list(relay())

    inspect()
    with transaction.atomic():
        send_receipt.delay()
        tasks.send_receipt.delay()


def mutations():
    items = [1]
    jobs = (send_receipt.delay(i) for i in items)
    handlers = [send_receipt]

    def change():
        alias = items
        alias.clear()
        handlers[0] = None
        send_receipt.delay = other

    change()
    with transaction.atomic():
        list(jobs)
        handlers[0].delay()
        send_receipt.delay()


def shadow():
    jobs = (send_receipt.delay(i) for i in range(3))

    def consume():
        def zip(values):
            return list(values)

        zip(jobs)

    consume()
    with transaction.atomic():
        list(jobs)


def cursor():
    jobs = (send_receipt.delay(i) for i in range(3))

    def inspect():
        register(jobs.__next__)

    inspect()
    with transaction.atomic():
        list(jobs)
