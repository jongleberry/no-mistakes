from django.db import transaction
from .tasks import send_receipt
from .util import zip, map, filter, iter, enumerate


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


def module_zip():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        zip((next(jobs) for _ in range(3)))
    consume()
    with transaction.atomic():
        list(jobs)


def module_map():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        map(str, (next(jobs) for _ in range(3)))
    consume()
    with transaction.atomic():
        list(jobs)


def module_filter():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        filter(bool, (next(jobs) for _ in range(3)))
    consume()
    with transaction.atomic():
        list(jobs)


def module_iter():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        iter((next(jobs) for _ in range(3)))
    consume()
    with transaction.atomic():
        list(jobs)


def module_enumerate():
    jobs = (send_receipt.delay(i) for i in range(3))
    def consume():
        enumerate((next(jobs) for _ in range(3)))
    consume()
    with transaction.atomic():
        list(jobs)
