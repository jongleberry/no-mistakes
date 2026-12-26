from shop.orders import Status

def replace():
    global Status
    from shop.users import Status

def run():
    replace()

run()
