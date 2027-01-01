package priority

type reader interface{ ReadWeight() int }
type reading int

func (r reading) ReadWeight() int { return int(r) }

var _ reader = reading(0)
