from celery import shared_task
from example.db import atomic


@shared_task
def send_mail():
    return None


def handler():
    with atomic():
        send_mail.delay()
    send_mail.delay()
