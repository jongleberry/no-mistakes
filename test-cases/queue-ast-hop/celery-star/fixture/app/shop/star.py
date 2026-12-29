from shop.tasks import *

def notify(to):
    send_email.delay(to)

def shadow(send_email):
    send_email.delay("local")
