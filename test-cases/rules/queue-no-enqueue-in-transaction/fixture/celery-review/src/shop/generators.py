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


def operators(items, combine):
    results = []
    with transaction.atomic():
        map(combine, [1], (send_receipt.delay(i) for i in items))
        list(map(combine, [1], (send_receipt.delay(i) for i in items)))
        jobs = map(combine, [1], [2], schedule(items))
        list(jobs)
        list(zip([1], schedule(items)))
        results += (send_receipt.delay(i) for i in items)
        a, b = (send_receipt.delay(i) for i in (1, 2))
        [c, d] = schedule(items)
        a in (send_receipt.delay(i) for i in items)
        b not in schedule(items)
        pending = map(combine, schedule(items), schedule(items))
    list(pending)


def step(items):
    yield 1
    yield send_receipt.delay(items[0])


def partial(items):
    with transaction.atomic():
        next(step(items))
        any(step(items))
        all(step(items))
        list(step(items))
        for value in step(items):
            break
        list(map(str, schedule(items)))


def adapters(items):
    import itertools

    pending = itertools.islice((send_receipt.delay(i) for i in items), 1)
    with transaction.atomic():
        list(pending)


def reread(items, flag):
    jobs = (send_receipt.delay(i) for i in items)
    alias = jobs
    list(jobs)
    pending = schedule(items)
    next(pending)
    maybe = schedule(items)
    if flag:
        list(maybe)
    with transaction.atomic():
        list(jobs)
        list(alias)
        list(pending)
        list(maybe)
        jobs = schedule(items)
        list(jobs)
        list(jobs)


def captured_input(items):
    jobs = (send_receipt.delay(i) for i in items)
    outer = (x for x in jobs)
    jobs = []
    initial = []
    empty = (x for x in initial)
    initial = schedule(items)
    with transaction.atomic():
        list(outer)
        list(empty)
        list(initial)


def conditional_adapter(items, flag):
    from itertools import islice

    def discard(source, count):
        return []

    adapter = discard
    if flag:
        adapter = islice
    jobs = schedule(items)
    view = adapter(jobs, 1)
    with transaction.atomic():
        list(view)
