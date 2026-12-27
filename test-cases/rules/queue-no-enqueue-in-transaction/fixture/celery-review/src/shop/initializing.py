from django.db import transaction
from .tasks import send_receipt


class DryRunTask:
    def delay(self):
        pass


task = DryRunTask()
other = send_receipt


def dispatch():
    task.delay()


def submit():
    other.delay()


with transaction.atomic():
    dispatch()
    submit()

task = send_receipt
other = DryRunTask()

with transaction.atomic():
    dispatch()
    submit()
