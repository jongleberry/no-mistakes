package scores

type Scores []int

func (s Scores) Len() int           { return len(s) }
func (s Scores) Swap(i, j int)      { s[i], s[j] = s[j], s[i] }
func (s Scores) Less(i, j int) bool { return s[i] < s[j] }
func (s Scores) Unused() int        { return 0 }
