from celery import shared_task
from django.db.transaction import atomic


@shared_task
def send_mail():
    return None


def with_scope_cases(lock, fake):
    with lock:
        pending = send_mail
    with atomic():
        pending.delay()

    with lock:
        send_mail = fake
    with atomic():
        send_mail.delay()

    with lock as send_mail:
        pass
    with atomic():
        send_mail.delay()
