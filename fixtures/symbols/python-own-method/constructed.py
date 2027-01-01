from models import Base, OrderError, Order


def read():
    base = Base()
    error = OrderError()
    order = Order()
    base.price()
    error.code()
    order.amount()
