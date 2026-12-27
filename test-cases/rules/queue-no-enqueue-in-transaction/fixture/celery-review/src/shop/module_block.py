from django.db import transaction
from .tasks import send_receipt


with transaction.atomic():
    def deferred():
        send_receipt.delay(1)

    def dispatch():
        send_receipt.delay(2)

    transaction.on_commit(deferred)
    dispatch()
