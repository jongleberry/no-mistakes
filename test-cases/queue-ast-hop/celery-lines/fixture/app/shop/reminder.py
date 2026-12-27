from shop.api import notify

def remind(to):
    notify.delay(to)
