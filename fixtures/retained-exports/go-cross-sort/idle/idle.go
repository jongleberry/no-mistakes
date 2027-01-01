package idle

type Idle []int

func (s Idle) Len() int           { return len(s) }
func (s Idle) Swap(i, j int)      { s[i], s[j] = s[j], s[i] }
func (s Idle) Less(i, j int) bool { return s[i] < s[j] }
