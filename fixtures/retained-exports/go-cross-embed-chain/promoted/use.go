package promoted

import (
	"example.org/promotedchain/bridge"
	"example.org/promotedchain/pointers"
	"example.org/promotedchain/qualified"
	"example.org/promotedchain/shapes"
)

type Combined struct {
	shapes.Generic[int]
	bridge.Bridge[int]
	qualified.Record
	pointers.Pointer
}
