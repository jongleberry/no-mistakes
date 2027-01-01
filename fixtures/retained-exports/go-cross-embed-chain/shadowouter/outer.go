package shadowouter

import . "example.org/promotedchain/shadowmid"

type inner struct{}

type Outer struct{ inner }

var _ = Exported{}
