package api

import "example.com/shop/cart"

func Handler() string { return cart.Label(100) }
