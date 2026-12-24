from tasks.mail import send_mail


def create_order(order_id):
    send_mail.delay(order_id)
