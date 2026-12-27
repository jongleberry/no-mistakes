from celery import shared_task
from shop.external import notify as alert

@shared_task
def refresh():
    pass

def run():
    alert.apply_async()
    alert.delay()

import shop.tasks as tasks

def welcome(to):
    tasks.send_email.apply_async(args=[to])
