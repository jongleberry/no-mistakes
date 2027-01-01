package qualified

import "example.org/promotedchain/origin"

type Record origin.Record

func (Record) Store([]byte) {}
