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


def conditional(ready, seen):
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3)) if ready else []
        seen.extend(g)
    consume()
    with transaction.atomic():
        list(jobs)


def boolean(seen):
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3)) or []
        seen.extend(g)
    consume()
    with transaction.atomic():
        list(jobs)


def annotated(seen):
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g: object = (next(jobs) for _ in range(3)) or []
        seen.extend(g)
    consume()
    with transaction.atomic():
        list(jobs)


def nested():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3))
        def inner():
            list(g)
        inner()
    consume()
    with transaction.atomic():
        list(jobs)


def closure():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3))
        (lambda: list(g))()
    consume()
    with transaction.atomic():
        list(jobs)


def comprehension():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3))
        [x for x in g]
    consume()
    with transaction.atomic():
        list(jobs)


def class_body():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3))
        class Drain:
            values = list(g)
    consume()
    with transaction.atomic():
        list(jobs)


def container():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        box = [(next(jobs) for _ in range(3))]
        list(box[0])
    consume()
    with transaction.atomic():
        list(jobs)


def attribute():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        box.values = (next(jobs) for _ in range(3))
        list(box.values)
    consume()
    with transaction.atomic():
        list(jobs)


def default():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3))
        def inner(values=list(g)):
            pass
    consume()
    with transaction.atomic():
        list(jobs)


def returned():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3))
        return g
    consume()
    with transaction.atomic():
        list(jobs)


def walrus():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        list(g := (next(jobs) for _ in range(3)))
    consume()
    with transaction.atomic():
        list(jobs)


def unpacking():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        first, *rest = (next(jobs) for _ in range(3))
    consume()
    with transaction.atomic():
        list(jobs)


def outer(g):
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        nonlocal g
        g = (next(jobs) for _ in range(3))
    consume()
    with transaction.atomic():
        list(jobs)


def module():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        global g
        g = (next(jobs) for _ in range(3))
    consume()
    with transaction.atomic():
        list(jobs)


def unused():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3))
    consume()
    with transaction.atomic():
        list(jobs)


def eager():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (x for x in list(jobs))
    consume()
    with transaction.atomic():
        list(jobs)


def augmented():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3))
        g += other
    consume()
    with transaction.atomic():
        list(jobs)


def nested_yield():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3))
        def inner():
            yield from g
        list(inner())
    consume()
    with transaction.atomic():
        list(jobs)


def nested_return():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3))
        def inner():
            return g
        list(inner())
    consume()
    with transaction.atomic():
        list(jobs)


def nested_loop():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        g = (next(jobs) for _ in range(3))
        def inner():
            for _ in g:
                pass
        inner()
    consume()
    with transaction.atomic():
        list(jobs)


def enclosing_zip(zip):
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        zip((next(jobs) for _ in range(3)))
    consume()
    with transaction.atomic():
        list(jobs)


def enclosing_map(map):
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        map(str, (next(jobs) for _ in range(3)))
    consume()
    with transaction.atomic():
        list(jobs)


def enclosing_filter(filter):
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        filter(bool, (next(jobs) for _ in range(3)))
    consume()
    with transaction.atomic():
        list(jobs)


def enclosing_iter(iter):
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        iter((next(jobs) for _ in range(3)))
    consume()
    with transaction.atomic():
        list(jobs)


def enclosing_enumerate(enumerate):
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        enumerate((next(jobs) for _ in range(3)))
    consume()
    with transaction.atomic():
        list(jobs)


def list_copy():
    items = [1, 2]
    jobs = (send_receipt.delay(i) for i in items)
    def consume():
        list(items)
    consume()
    with transaction.atomic():
        list(jobs)


def shadowed_list(list):
    items = [1, 2]
    jobs = (send_receipt.delay(i) for i in items)
    def consume():
        list(items)
    consume()
    with transaction.atomic():
        list(jobs)


def changed_task():
    task = send_receipt
    def consume():
        def swap():
            nonlocal task
            task = other
        g = (swap() for _ in range(3))
        (lambda: list(g))()
    consume()
    with transaction.atomic():
        task.delay()
        send_receipt.delay()
