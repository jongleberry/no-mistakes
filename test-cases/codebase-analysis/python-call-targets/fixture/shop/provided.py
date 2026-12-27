from shop.setup import create_app

app = create_app()


@app.get("/products")
def factory_products():
    return []


def register(router):
    @router.get("/products")
    def passed_products():
        return []
