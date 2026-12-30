package runner

type stale []int

func (s stale) Len() int           { return len(s) }
func (s stale) Swap(i, j int)      { s[i], s[j] = s[j], s[i] }
func (s stale) Less(i, j int) bool { return s[i] < s[j] }
