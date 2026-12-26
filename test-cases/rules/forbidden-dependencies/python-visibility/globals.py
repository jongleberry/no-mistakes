import shop.orders as orders

def outer(orders):
    def render():
        global orders
        return orders.Status()
    return render
