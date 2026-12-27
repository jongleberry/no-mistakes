from shop.tasks import send_email

def signup(to):
    send_email.delay(to)
