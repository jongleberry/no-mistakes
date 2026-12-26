import shop.orders as harbor
def ignore(fn): return lambda: None
@ignore
def replace():
    global harbor
    import shop.users as harbor
replace()
harbor.Status()
