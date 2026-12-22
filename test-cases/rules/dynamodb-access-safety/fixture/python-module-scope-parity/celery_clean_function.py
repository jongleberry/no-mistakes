import os
from celery import Celery
from django.db.transaction import atomic
from example.db import atomic as alt_atomic


def make_ctx():
    return object()


def make_fake():
    return object()


def should_retry():
    return False


def run_checks():
    mode = os.environ.get("MODE", "")
    endpoints = os.environ.get("ENDPOINTS", "").split(",")

    if os.environ.get("USE_ALT_TX"):
        from example.db import atomic

    app = Celery("shop")
    if os.environ.get("IS_OFFLINE"):
        app = Celery("shop-local")

    @app.task
    def send_receipt():
        return None

    if mode == "local":
        tx_branch = atomic
        app_branch = Celery("branch-local")
    elif mode == "stage":
        tx_branch = alt_atomic
        app_branch = Celery("branch-stage")
    else:
        tx_branch = atomic
        app_branch = Celery("branch-prod")

    tx_for = atomic
    app_for = Celery("for-init")
    for _ in endpoints:
        tx_for = alt_atomic
        app_for = Celery("for-next")

    for _ in ["http://localhost:8000"]:
        tx_for_ne = atomic
        app_for_ne = Celery("for-ne")

    tx_while = atomic
    app_while = Celery("while-init")
    while should_retry():
        tx_while = alt_atomic
        app_while = Celery("while-next")

    try:
        tx_try = atomic
        app_try = Celery("try-a")
    except RuntimeError:
        tx_try = alt_atomic
        app_try = Celery("try-b")
    finally:
        tx_fin = atomic
        app_fin = Celery("fin")

    with make_ctx():
        tx_with = atomic
        app_with = Celery("with")

    match mode:
        case "local":
            tx_match = atomic
            app_match = Celery("match-local")
        case _:
            tx_match = alt_atomic
            app_match = Celery("match-default")

    if mode == "a":
        fake = make_fake()
    else:
        fake = make_fake()

    with atomic():
        fake.send_task("orders.fake")
    with tx_branch():
        pass
    with tx_for():
        pass
    with tx_for_ne():
        pass
    with tx_while():
        pass
    with tx_try():
        pass
    with tx_fin():
        pass
    with tx_with():
        pass
    with tx_match():
        pass
    send_receipt.delay()
    app.send_task("orders.outside")
    app_branch.send_task("orders.branch")
    app_for.send_task("orders.for")
    app_for_ne.send_task("orders.for_ne")
    app_while.send_task("orders.while")
    app_try.send_task("orders.try")
    app_fin.send_task("orders.fin")
    app_with.send_task("orders.with")
    app_match.send_task("orders.match")
