import shop.orders as harbor
def recurse(done):
    if done:
        return
    recurse(True)
recurse(False)
harbor.Status()
