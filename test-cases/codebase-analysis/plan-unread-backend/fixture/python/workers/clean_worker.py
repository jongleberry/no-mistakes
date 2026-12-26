from python.jobs import format_job


def handle(consumer):
    consumer.subscribe(["orders.paid"])
    return format_job("paid")
