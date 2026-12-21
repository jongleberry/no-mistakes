from celery import shared_task
import django.db.transaction
import django.contrib.auth
import django.db.transaction as dtx
from django import db
import example.tasks
import other.django


@shared_task
def send_mail():
    return None


def dotted_tx_cases():
    with django.db.transaction.atomic():
        send_mail.delay()
    with dtx.atomic():
        send_mail.delay()
    with db.transaction.atomic():
        example.tasks.notify_order.delay()
    tx = django.db.transaction.atomic
    with tx():
        send_mail.delay()
    alias_task = example.tasks.notify_order
    with dtx.atomic():
        alias_task.delay()


@django.db.transaction.atomic
def decorated_plain():
    send_mail.delay()


@django.db.transaction.atomic()
def decorated_call():
    send_mail.delay()


def dotted_controls(django):
    with django.db.transaction.atomic():
        send_mail.delay()
    with other.django.atomic():
        send_mail.delay()


def wrong_nesting():
    with django.atomic():
        send_mail.delay()
