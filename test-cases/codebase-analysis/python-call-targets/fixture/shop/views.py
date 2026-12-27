from shop.instance import app as store


@store.get("/products")
def products():
    return []
