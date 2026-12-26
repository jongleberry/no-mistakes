def send_refunded(producer):
    producer.send("orders.refunded", b"ok")
