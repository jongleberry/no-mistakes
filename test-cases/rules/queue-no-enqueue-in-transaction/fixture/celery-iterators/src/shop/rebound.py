from django.db import transaction
from .tasks import send_receipt


def submit(wrap):
    jobs = (send_receipt.delay(i) for i in [1])
    alias = jobs
    fresh = (send_receipt.delay(i) for i in [2])
    if wrap:
        jobs = (x for x in jobs)
    list(jobs)
    with transaction.atomic():
        list(alias)
        list(fresh)
