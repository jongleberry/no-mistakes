package opaqueonly

import "example.org/promotedchain/base"

func (OpaqueWorker[T]) Use(value base.Base) {}
