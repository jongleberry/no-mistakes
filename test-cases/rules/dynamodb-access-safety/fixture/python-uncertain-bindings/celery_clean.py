import celery
from celery import Celery, shared_task
from django.db import transaction
from django.db.transaction import atomic
import example.tasks as pub


@shared_task
def send_receipt():
    return None


def clean_twins(testing, items, other):
    # All-branch rebind to unrelated values (definitely not a tx boundary)
    tx_a = atomic
    tx_a = other
    with tx_a():
        send_receipt.delay()

    mod_tx = transaction
    mod_tx = other
    with mod_tx.atomic():
        send_receipt.delay()

    # Enqueues strictly outside any transaction (even with uncertain receivers)
    c_mod = celery
    if testing:
        c_mod = other
    c_mod.Celery("shop").send_task("orders.outside")

    c_cls = Celery
    if testing:
        c_cls = other
    c_cls("shop").send_task("orders.outside_cls")

    st = shared_task
    if testing:
        st = other

    @st
    def maybe_shared():
        return None

    maybe_shared.delay()

    mod_pub = pub
    if testing:
        mod_pub = other
    mod_pub.notify_order.delay()

    # Empty body inside uncertain transaction boundary
    w_tx = atomic
    _ = testing and (w_tx := other)
    with w_tx():
        pass

    # Same-kind conditional walrus stays definite; no enqueue inside
    same_tx = atomic
    _ = testing and (same_tx := atomic)
    with same_tx():
        pass
