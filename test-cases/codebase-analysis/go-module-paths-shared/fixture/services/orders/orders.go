package orders

import "example.com/demo/services/orders/store"

func Place() string {
	return store.Load()
}
