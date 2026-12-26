import shop.orders as harbor
def render():
    yield harbor.Status()
pending = render()
import shop.users as harbor
next(pending)
