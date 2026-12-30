package shadowiface

import "example.org/promotedchain/shadowouter"

type HiddenInterface interface {
	Hidden() int
}

func Use(hidden HiddenInterface, outer shadowouter.Outer) {}
