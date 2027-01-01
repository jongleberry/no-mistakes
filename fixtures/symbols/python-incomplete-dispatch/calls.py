from bases import Catalog, ChargeError, Product, Plain


def quotes(catalog: Catalog, error: ChargeError, product: Product, plain: Plain):
    catalog.price()
    error.price()
    product.price()
    plain.price()
    Product().price()


def labels():
    from children import Local

    return Local().label()
