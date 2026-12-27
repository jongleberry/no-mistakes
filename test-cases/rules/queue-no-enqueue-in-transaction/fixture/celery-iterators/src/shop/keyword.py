from django.db import transaction
from .tasks import send_receipt


def submit(items):
    with transaction.atomic():
        list(enumerate(iterable=(send_receipt.delay(i) for i in items)))
        list(enumerate(send_receipt.delay(i) for i in items))
