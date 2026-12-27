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
