package dotuser

import . "example.org/promotedchain/dotwrap"

type DotFormatter interface {
	DotOnly() string
}

var _ DotFormatter = DotWrapper{}
