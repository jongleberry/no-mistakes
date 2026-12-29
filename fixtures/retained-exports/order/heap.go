package priority

type weights []int

func (w weights) Less(i, j int) bool { return w[i] > w[j] }
func (w weights) Len() int           { return len(w) }
func (w weights) Swap(i, j int)      { w[i], w[j] = w[j], w[i] }
