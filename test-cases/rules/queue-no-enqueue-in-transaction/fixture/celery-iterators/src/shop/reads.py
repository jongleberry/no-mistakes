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


def escapes(ready):
    returned = (send_receipt.delay(i) for i in range(3))
    augmented = (send_receipt.delay(i) for i in range(3))
    annotated = (send_receipt.delay(i) for i in range(3))
    conditional = (send_receipt.delay(i) for i in range(3))
    unused = (send_receipt.delay(i) for i in range(3))

    def step():
        return (next(returned) for _ in range(3))

    def consume():
        seen = []
        seen.extend(step())
        seen += (next(augmented) for _ in range(3))
        g: object = (next(annotated) for _ in range(3))
        seen.extend(g)
        seen.extend((next(conditional) for _ in range(3)) if ready else [])
        saved = (next(unused) for _ in range(3))

    consume()
    with transaction.atomic():
        list(returned)
        list(augmented)
        list(annotated)
        list(conditional)
        list(unused)


def inputs():
    items = iter([1, 2])
    more = iter([1, 2])
    stable = [1, 2]
    jobs = (send_receipt.delay(i) for i in items)
    loop = (send_receipt.delay(i) for i in more)
    fresh = (send_receipt.delay(i) for i in stable)

    def consume():
        list(items)
        for _ in more:
            pass
        list(stable)

    consume()
    with transaction.atomic():
        list(jobs)
        list(loop)
        list(fresh)


def untouched():
    items = iter([1, 2])
    jobs = (send_receipt.delay(i) for i in items)

    def noop():
        pass

    noop()
    with transaction.atomic():
        list(jobs)


def repeatable():
    pair = (1, 2)
    keys = {"a": 1}
    values = {1, 2}
    text = "ab"
    numbers = range(2)
    jobs = (send_receipt.delay(i) for i in pair for _ in keys
            for _ in values for _ in text for _ in numbers)

    def consume():
        list(pair)
        list(keys)
        list(values)
        list(text)
        list(numbers)

    consume()
    with transaction.atomic():
        list(jobs)
