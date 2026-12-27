package bindings

import (
	a "example.com/demo/duplicates"
	b "example.com/demo/duplicates"
)

func Explicit() {
	a.Send()
	b.Other()
}
