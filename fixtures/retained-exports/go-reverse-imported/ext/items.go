package ext

type Items []int

func (s Items) Len() int           { return len(s) }
func (s Items) Swap(i, j int)      { s[i], s[j] = s[j], s[i] }
func (s Items) Less(i, j int) bool { return s[i] < s[j] }
func (s Items) Unused() int        { return 0 }
