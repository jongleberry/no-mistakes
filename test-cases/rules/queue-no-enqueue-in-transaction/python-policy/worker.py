from celery import shared_task
from django.db.transaction import atomic
from proj.celery import app


@shared_task
def send_receipt(order_id):
    return order_id


@app.task
def sync_ledger(order_id):
    return order_id


class LocalTimer:
    def delay(self, _order_id):
        return None


def checkout(order_id):
    timer = LocalTimer()
    with atomic():
        send_receipt.delay(order_id)
        sync_ledger.delay(order_id)
        timer.delay(order_id)
