def apply(mp):
    mp.setattr("shop.pricing.price", lambda: 2)
    mp.delattr(input())
