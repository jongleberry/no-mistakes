from cart import Basket, Cart


def branches(fast):
    if fast:
        cart = Cart()
    else:
        cart = Basket()
    print(cart.total())


def loop_rebind(items):
    cart = Cart()
    for cart in items:
        pass
    print(cart.total())


def tuple_rebind(load):
    cart = Cart()
    cart, other = load()
    print(cart.total())


def chained_rebind(other):
    cart = Cart()
    alias = cart = other()
    print(cart.total())


def with_rebind(open_item):
    cart = Cart()
    with open_item() as cart:
        pass
    print(cart.total())


def except_rebind():
    cart = Cart()
    try:
        pass
    except Exception as cart:
        pass
    print(cart.total())


def match_rebind(value):
    cart = Cart()
    match value:
        case {"cart": cart}:
            pass
    print(cart.total())


def walrus_rebind(make):
    cart = Cart()
    if (cart := make()):
        pass
    print(cart.total())


def augmented_rebind():
    cart = Cart()
    cart += 1
    print(cart.total())


def deleted_rebind():
    cart = Cart()
    del cart
    print(cart.total())


def loop_late_rebind(items):
    cart = Cart()
    for item in items:
        print(cart.total())
        cart = Basket()


def comprehension_scope(items):
    cart = Cart()
    values = [cart.total() for cart in items]
    print(cart.total())
    return values


def lambda_scope():
    cart = Cart()
    callback = lambda cart: cart.total()
    print(cart.total())
    return callback


cart = Cart()


def use_global():
    print(cart.total())


def global_rebind():
    global cart
    cart = Basket()



def constructor_rebind(items):
    for Cart in items:
        pass
    cart = Cart()
    print(cart.total())
