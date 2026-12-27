from celery import Celery, shared_task
from django.db import transaction
from functools import partial
from .tasks import send_receipt
from .other import unknown

app = Celery("shop")


@shared_task(bind=True, name="shop.sweep")
def sweep(self, page):
    with transaction.atomic():
        self.delay(page + 1)
        self.apply_async(args=[page + 2])
        raise self.retry()


@app.task(bind=True)
def cleanup(task, page):
    with transaction.atomic():
        task.delay(page)


@shared_task
def local_task(page):
    pass


def through(page):
    with transaction.atomic():
        helper(page)
        relay(page)
        local_task.delay(page)
        send_receipt.delay(page)
        unknown.delay(page)


def helper(page):
    local_task.delay(page)


def relay(page):
    helper(page)


def deferred(page):
    with transaction.atomic():
        def callback():
            helper(page)

        transaction.on_commit(lambda: helper(page))
        transaction.on_commit(partial(helper, page))
        transaction.on_commit(callback)
    helper(page)


@shared_task(bind=False)
def unrelated(self):
    with transaction.atomic():
        self.delay()
        self.retry()


def shadowed(helper, page):
    with transaction.atomic():
        helper(page)


def maybe_helper(page, choose):
    send = helper
    if choose:
        send = print
    with transaction.atomic():
        send(page)


def recursive(page):
    if page:
        recursive(page - 1)
    local_task.delay(page)


def generator(page):
    yield local_task.delay(page)


async def coroutine(page):
    local_task.delay(page)


def dispatch(page):
    with transaction.atomic():
        recursive(page)
        generator(page)
        coroutine(page)
