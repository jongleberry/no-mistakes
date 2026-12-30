package consumer

import "example.org/promotedchain/promoted"

type Defined promoted.Wrapper
type Printer interface{ Print() int }

var _ Printer = Defined{}
