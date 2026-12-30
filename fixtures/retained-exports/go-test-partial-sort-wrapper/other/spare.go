package other

type Spare []int

func (s Spare) Len() int           { return len(s) }
func (s Spare) Less(i, j int) bool { return s[i] < s[j] }
func (s Spare) Swap(i, j int)      { s[i], s[j] = s[j], s[i] }
