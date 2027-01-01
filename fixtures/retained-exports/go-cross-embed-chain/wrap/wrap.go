package wrap

import "example.org/promotedchain/base"

type Wrapper struct{ base.Base }

func (Wrapper) Unused() int { return 0 }
