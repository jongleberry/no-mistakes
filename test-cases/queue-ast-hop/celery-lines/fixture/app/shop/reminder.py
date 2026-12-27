from shop.api import notify

def remind(to):
    notify.delay(to)

from shop.unmatched import StockSync

def sync():
    StockSync.run.delay()
