from django.db import transaction
from .tasks import send_receipt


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
    with transaction.atomic():
        send_receipt.delay(2)
        x = [page(), send_receipt.delay(3)]
        x = [send_receipt.delay(4), page()]
        x = (page(), send_receipt.delay(5))
        x = (send_receipt.delay(6), page())
        consume(page(), send_receipt.delay(7))
        consume(send_receipt.delay(8), page())
        x = send_receipt.delay(9) if page() else None
        x = page() if send_receipt.delay(10) else None


def other():
    pass


def rebind():
    task = send_receipt

    def swap():
        nonlocal task
        task = other

    swap()
    with transaction.atomic():
        task.delay(1)
        send_receipt.delay(11)


def replace_global():
    global shared
    shared = send_receipt

    def swap():
        global shared
        shared = other

    swap()
    with transaction.atomic():
        shared.delay(2)


def replace_generator():
    jobs = (send_receipt.delay(i) for i in range(3))

    def swap():
        nonlocal jobs
        jobs = iter(())

    swap()
    with transaction.atomic():
        list(jobs)


def mutate_list():
    items = [1]
    jobs = (send_receipt.delay(i) for i in items)
    stable = (send_receipt.delay(i) for i in range(3))

    def clear():
        items.clear()

    clear()
    with transaction.atomic():
        list(jobs)
        list(stable)


def queued_alias():
    task = send_receipt

    def swap():
        nonlocal task
        task = other

    with transaction.atomic():
        x = [task.delay(12), swap(), task.delay(13)]


def queued_generator():
    jobs = (send_receipt.delay(i) for i in range(3))

    def swap():
        nonlocal jobs
        jobs = iter(())

    with transaction.atomic():
        x = [swap(), list(jobs)]


def captured_tasks():
    tasks = [send_receipt]
    saved = send_receipt

    def swap():
        tasks[0] = other

    def wrapper():
        swap()

    wrapper()
    with transaction.atomic():
        tasks[0].delay(14)
        saved.delay(15)


def captured_iterator():
    items = [1]
    original = (send_receipt.delay(i) for i in items)
    jobs = (send_receipt.delay(i) for i in range(3))
    alias = jobs

    def reset():
        nonlocal items
        items = []
        next(jobs)

    reset()
    with transaction.atomic():
        list(original)
        list(alias)


def drain():
    jobs = (send_receipt.delay(i) for i in range(3))

    def consume():
        for _ in jobs:
            pass

    consume()
    with transaction.atomic():
        list(jobs)


def introduce():
    task = None

    def assign():
        nonlocal task
        task = send_receipt

    assign()
    with transaction.atomic():
        task.delay(100)


def indirect():
    task = send_receipt

    def swap():
        def inner():
            nonlocal task
            task = other
        inner()

    swap()
    with transaction.atomic():
        task.delay(101)
        send_receipt.delay(102)


def consumers():
    comp = (send_receipt.delay(i) for i in range(3))
    unpack = (send_receipt.delay(i) for i in range(3))
    membership = (send_receipt.delay(i) for i in range(3))
    ordered = (send_receipt.delay(i) for i in range(3))
    some = (send_receipt.delay(i) for i in range(3))
    every = (send_receipt.delay(i) for i in range(3))
    pairs = (send_receipt.delay(i) for i in range(3))
    indexed = (send_receipt.delay(i) for i in range(3))
    delegated = (send_receipt.delay(i) for i in range(3))
    untouched = (send_receipt.delay(i) for i in range(3))

    def consume():
        [item for item in comp]
        [*unpack]
        None in membership
        sorted(ordered)
        any(some)
        all(every)
        list(zip(range(3), pairs))
        for item in enumerate(indexed):
            pass

        def relay():
            yield from delegated

        list(relay())
        zip(untouched)
        enumerate(untouched)

    consume()
    with transaction.atomic():
        list(comp)
        list(unpack)
        list(membership)
        list(ordered)
        list(some)
        list(every)
        list(pairs)
        list(indexed)
        list(delegated)
        list(untouched)


def bindings():
    imported = loop = context = named = None
    deleted = saved = send_receipt

    def change():
        nonlocal imported, loop, context, named, deleted
        from .tasks import send_receipt as imported
        for loop in [send_receipt]:
            pass
        with manager() as context:
            pass
        (named := send_receipt)
        del deleted

        def unused():
            nonlocal saved
            saved = other

        register(unused)
        return unused

    change()
    with transaction.atomic():
        imported.delay()
        loop.delay()
        context.delay()
        named.delay()
        deleted.delay()
        saved.delay()


global_task = None


def introduce_global():
    def assign():
        global global_task
        global_task = send_receipt

    assign()
    with transaction.atomic():
        global_task.delay()


def builtin_reads():
    one = (send_receipt.delay(i) for i in range(3))
    two = (send_receipt.delay(i) for i in range(3))
    three = (send_receipt.delay(i) for i in range(3))
    four = (send_receipt.delay(i) for i in range(3))
    five = (send_receipt.delay(i) for i in range(3))

    def consume():
        next(one)
        list(two)
        tuple(three)
        set(four)
        sum(five)

    consume()
    with transaction.atomic():
        list(one)
        list(two)
        list(three)
        list(four)
        list(five)


def later():
    task = send_receipt
    jobs = (send_receipt.delay(i) for i in range(3))

    def change():
        def swap():
            nonlocal task
            task = other

        callback = swap
        view = enumerate(jobs)
        callback()
        list(view)

    change()
    with transaction.atomic():
        task.delay()
        list(jobs)


def hidden():
    task = send_receipt

    def change():
        task = None

        def swap():
            nonlocal task
            task = other

        swap()

    change()
    with transaction.atomic():
        task.delay()


def delegation():
    jobs = (send_receipt.delay(i) for i in range(3))
    unpacked = (send_receipt.delay(i) for i in range(3))
    mapped = (send_receipt.delay(i) for i in range(3))
    saved = (send_receipt.delay(i) for i in range(3))

    def relay():
        yield from jobs

    def consume():
        def inner():
            if again:
                inner()
            first, *rest = unpacked
            list(i for i in mapped if i)

        inner()
        list(relay())
        unused = (i for i in saved)

    consume()
    with transaction.atomic():
        list(jobs)
        list(unpacked)
        list(mapped)
        list(saved)


def captured_views():
    jobs = (send_receipt.delay(i) for i in range(3))
    others = (send_receipt.delay(i) for i in range(3))
    pairs = zip(range(3), jobs)
    mapped = (i for i in others)

    def consume():
        list(pairs)
        list(mapped)

    consume()
    with transaction.atomic():
        list(jobs)
        list(others)


def sibling_extend():
    jobs = (send_receipt.delay(i) for i in range(3))
    seen = []

    def step():
        return next(jobs)

    def consume():
        seen.extend(step() for _ in range(3))

    consume()
    with transaction.atomic():
        list(jobs)


def local_extend():
    jobs = (send_receipt.delay(i) for i in range(3))
    seen = []

    def consume():
        def step():
            return next(jobs)

        seen.extend(step() for _ in range(3))

    consume()
    with transaction.atomic():
        list(jobs)


def stored_extend():
    jobs = (send_receipt.delay(i) for i in range(3))
    seen = []

    def step():
        return next(jobs)

    def consume():
        g = (step() for _ in range(3))
        seen.extend(g)

    consume()
    with transaction.atomic():
        list(jobs)


def joins(sep):
    jobs = (send_receipt.delay(i) for i in range(3))
    literal = (send_receipt.delay(i) for i in range(3))
    keyword = (send_receipt.delay(i) for i in range(3))
    saved = (send_receipt.delay(i) for i in range(3))

    def consume():
        sep.join(str(next(jobs)) for _ in range(3))
        ",".join(str(next(literal)) for _ in range(3))
        collect(values=(next(keyword) for _ in range(3)))
        unused = (next(saved) for _ in range(3))
        enumerate(unused)
        zip((next(saved) for _ in range(3)))

    consume()
    with transaction.atomic():
        list(jobs)
        list(literal)
        list(keyword)
        list(saved)


def generator_aliases():
    jobs = (send_receipt.delay(i) for i in range(3))
    siblings = (send_receipt.delay(i) for i in range(3))
    task = None

    def sibling():
        nonlocal task
        task = send_receipt
        yield next(siblings)

    def consume():
        def relay():
            yield next(jobs)

        alias = relay
        list(alias())
        first = sibling
        first()
        later = first
        list(later())

    consume()
    with transaction.atomic():
        list(jobs)
        list(siblings)
        task.delay()


def stored_argument():
    jobs = (send_receipt.delay(i) for i in range(3))

    def consume():
        collect(values=jobs, callback=send_receipt)

    consume()
    with transaction.atomic():
        list(jobs)
        send_receipt.delay(103)
