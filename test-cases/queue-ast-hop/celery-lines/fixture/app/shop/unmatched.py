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

class InvoiceSync:
    @staticmethod
    @shared_task(name="invoices.sync")
    def run():
        pass

class StockSync:
    @staticmethod
    @shared_task(name="stock.sync")
    def run():
        pass

def schedule():
    InvoiceSync.run.delay()

def dispatch(refresh):
    refresh.delay()
