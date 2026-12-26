def send_paid(producer):
    producer.send("orders.paid", b"ok")
