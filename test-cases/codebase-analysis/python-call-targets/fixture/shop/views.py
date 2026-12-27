from shop.instance import app as store


router = store


@router.get("/products")
def products():
    return []
