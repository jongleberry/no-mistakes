# café
from python.jobs import format_job


def handle(consumer):
    consumer.subscribe(["orders.refunded"])
    return format_job("refunded")
