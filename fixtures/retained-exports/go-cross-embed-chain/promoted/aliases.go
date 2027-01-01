package promoted

import "example.org/promotedchain/aliases"

type Remote = aliases.Other
type Wrapper struct{ aliases.Original }
type Document struct {
	aliases.Local
	Remote
}
