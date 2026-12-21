import celery
from celery import current_app
from django.db.transaction import atomic
import example.tasks
from proj.celery import app
from proj.factory import make_app
from proj.reexport import shared_task as re_shared_task
import proj.sub
import proj.workers as proj_workers
from . import tasks as rel_tasks
from .celery import rel_app
from .tasks import send_invoice

factory_app = make_app()
re_app = app


@app.task
def app_task():
    return None


@app.task(name="custom.job")
def named_app_task():
    return None


@current_app.task
def curr_task():
    return None


@celery.current_app.task
def mod_curr_task():
    return None


@factory_app.task
def factory_task():
    return None


@re_shared_task
def re_shared_fn():
    return None


class LocalTimer:
    def delay(self, *_args):
        return None

    def apply_async(self, *_args, **_kwargs):
        return None

    def send_task(self, *_args):
        return None


def local_helper():
    return None


def external_positive_cases(manager):
    with atomic():
        app.send_task("audit.log")
        app_task.delay()
        named_app_task.apply_async(args=[1])
        current_app.send_task("curr.job")
        curr_task.delay()
        celery.current_app.send_task("mod.curr.job")
        mod_curr_task.apply_async()
        factory_app.send_task("factory.job")
        factory_task.delay()
        make_app().send_task("inline.factory")
        send_invoice.delay(1)
        send_invoice.apply_async(args=[1])
        rel_tasks.send_invoice.delay(1)
        rel_app.send_task("rel.job")
        proj_workers.app.send_task("mod.job")
        proj_workers.task_fn.delay()
        proj.sub.app.send_task("dotted.job")
        re_shared_fn.delay()
        re_app.send_task("alias.job")
        example.tasks.unlisted_task.delay()

    with atomic(), manager(example.tasks.notify_order.delay(1)):
        pass
    with atomic(), manager(send_invoice.delay(1)):
        pass


def external_negative_cases(fake, manager, on_commit):
    timer = LocalTimer()
    with atomic():
        timer.delay(1)
        timer.apply_async(args=[1])
        timer.send_task("noop")
        local_helper.delay()
        fake.delay()
        fake.send_task("x")
        app_task.s(1)
        on_commit(lambda: app.send_task("deferred"))

    shadowed = LocalTimer()
    with atomic():
        shadowed.send_task("shadowed")

    with manager(example.tasks.notify_order.delay(1)), atomic():
        pass

    app.send_task("after")
    send_invoice.delay("after")
