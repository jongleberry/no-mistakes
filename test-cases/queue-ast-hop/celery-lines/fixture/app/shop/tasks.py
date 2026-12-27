from celery import shared_task

@shared_task(name="mail.send")
def send_email(to):
    pass
