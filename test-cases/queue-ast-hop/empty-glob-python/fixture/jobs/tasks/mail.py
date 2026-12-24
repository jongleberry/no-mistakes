from celery import shared_task


@shared_task
def send_mail(order_id):
    return order_id
