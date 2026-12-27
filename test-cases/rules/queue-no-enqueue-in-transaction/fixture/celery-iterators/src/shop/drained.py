from django.db import transaction
from .tasks import send_receipt


def submit():
    jobs = (send_receipt.delay(i) for i in [1])
    fresh = (send_receipt.delay(i) for i in [2])
    list(zip(jobs, [1, 2]))
    with transaction.atomic():
        list(jobs)
        list(fresh)
