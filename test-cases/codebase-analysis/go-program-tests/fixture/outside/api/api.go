package api

import "example.com/outside/cart"

func Handle() int { return cart.Total() }
