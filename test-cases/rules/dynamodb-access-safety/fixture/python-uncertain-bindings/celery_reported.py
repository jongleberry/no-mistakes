import celery
from celery import Celery, shared_task
from django.db import transaction
from django.db.transaction import atomic
import example.tasks as pub


@shared_task
def send_receipt():
    return None


def tx_boundary_cases(testing, items, other):
    # TxBoundary: if without else, branch order [TxBoundary, other]
    tx_a = atomic
    if testing:
        tx_a = other
    with tx_a():
        send_receipt.delay()

    # TxBoundary: reverse branch order [other, TxBoundary]
    tx_b = other
    if testing:
        from django.db.transaction import atomic as tx_b
    with tx_b():
        send_receipt.delay()

    # TxBoundary: @atomic decorator
    dec_tx = atomic
    if testing:
        dec_tx = other

    @dec_tx
    def inside_dec():
        send_receipt.delay()

    # TxBoundary: conditional walrus (rebind existing & bind new)
    w_tx = atomic
    _ = testing and (w_tx := other)
    with w_tx():
        send_receipt.delay()

    _ = testing and (w_new_tx := atomic)
    with w_new_tx():
        send_receipt.delay()

    # TxBoundary: try/except, loop, match, del
    tx_try = atomic
    try:
        tx_try = other
    except RuntimeError:
        pass
    with tx_try():
        send_receipt.delay()

    tx_loop = atomic
    for _ in items:
        tx_loop = other
    with tx_loop():
        send_receipt.delay()

    tx_match = atomic
    match testing:
        case 1:
            tx_match = other
    with tx_match():
        send_receipt.delay()

    tx_del = atomic
    if testing:
        del tx_del
    with tx_del():
        send_receipt.delay()

    # Module tx prefix: with transaction.atomic(): and @transaction.atomic
    mod_tx = transaction
    if testing:
        import json as mod_tx
    with mod_tx.atomic():
        send_receipt.delay()

    @mod_tx.atomic
    def inside_mod_dec():
        send_receipt.delay()


def celery_kind_cases(testing, items, other):
    # Module publisher prefix
    mod_pub = pub
    if testing:
        mod_pub = other
    with atomic():
        mod_pub.notify_order.delay()

    # CeleryModule: .Celery(), .task, .shared_task, .current_app
    c_mod = celery
    if testing:
        import json as c_mod
    app_from_mod = c_mod.Celery("shop")
    with atomic():
        app_from_mod.send_task("orders.mod")
        c_mod.current_app.send_task("orders.cur")

    @c_mod.task
    def mod_task():
        return None

    with atomic():
        mod_task.delay()

    # CeleryCls: conditional walrus
    c_cls = Celery
    _ = testing and (c_cls := other)
    with atomic():
        c_cls("shop").send_task("orders.cls")

    # SharedTask, CeleryApp, Task (if, loop, match)
    st = shared_task
    if testing:
        st = other

    @st
    def maybe_shared():
        return None

    app = Celery("shop")
    for _ in items:
        app = other()

    t_var = send_receipt
    match testing:
        case 1:
            t_var = other

    with atomic():
        maybe_shared.delay()
        app.send_task("orders.app")
        t_var.delay()

    # External & ExternalSharedTask
    from external_pkg import helper, shared_task as ext_shared_task

    ext = helper
    if testing:
        ext = other
    ext_st = ext_shared_task
    if testing:
        ext_st = other

    @ext_st
    def maybe_ext_task():
        return None

    with atomic():
        ext.send_task("orders.ext")
        maybe_ext_task.delay()
