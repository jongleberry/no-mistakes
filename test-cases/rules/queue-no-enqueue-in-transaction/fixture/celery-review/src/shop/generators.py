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


def drained_in_expression(items, flag):
    printed = schedule(items)
    starred = schedule(items)
    comp = schedule(items)
    pair = schedule(items)
    wrapped = schedule(items)
    nested = schedule(items)
    maybe = schedule(items)
    untouched = schedule(items)
    print(list(printed))
    [*starred]
    [x for x in comp]
    a, b = pair
    list(x for x in wrapped)
    (1, tuple(nested))
    flag and list(maybe)
    lazy = (list(untouched) for _ in items)
    with transaction.atomic():
        list(printed)
        list(starred)
        list(comp)
        list(pair)
        list(wrapped)
        list(nested)
        list(maybe)
        list(untouched)


def partial_wrappers(items):
    with transaction.atomic():
        next(x for x in step(items))
        any(x for x in step(items))
        next(x for _ in items for x in step(items))
        list(x for x in step(items))
        list(x for _ in items for x in step(items))


def identity(source):
    return source


def local_view(items):
    view = identity(send_receipt.delay(i) for i in items)
    with transaction.atomic():
        list(view)


def conditional_reads(items, flag):
    from_lambda = schedule(items)
    deferred = lambda: list(from_lambda)
    changed = schedule(items)
    (list(changed), (changed := schedule(items)))
    hidden = schedule(items)
    [list(hidden) for hidden in items]
    conditional = schedule(items)
    print(list(conditional) if flag else None)
    with transaction.atomic():
        list(from_lambda)
        list(changed)
        list(hidden)
        list(conditional)


def preview(items):
    yield items


def plain(items):
    return []


def dispatch_alternatives(items, flag):
    chosen = schedule
    mixed = schedule
    if flag:
        chosen = preview
        mixed = plain
    later = chosen(items)
    with transaction.atomic():
        chosen(items)
        mixed(items)
        list(chosen(items))
        list(mixed(items))
        list(later)
        list(preview(items))


def local_alternatives(items, flag):
    def dry_run():
        yield 1

    def publish():
        yield send_receipt.delay(2)

    selected = dry_run
    if flag:
        selected = publish
    with transaction.atomic():
        list(selected())


def drain_after_partial(items, flag):
    jobs = schedule(items)
    alias = jobs
    next(jobs)
    list(alias)
    maybe = schedule(items)
    next(maybe)
    if flag:
        list(maybe)
    with transaction.atomic():
        list(jobs)
        list(alias)
        list(maybe)
        list(schedule(items))


def enqueue_async(items):
    yield send_receipt.apply_async(args=[items])


def two_publishers(items, flag):
    selected = schedule
    if flag:
        selected = enqueue_async
    with transaction.atomic():
        list(selected(items))
