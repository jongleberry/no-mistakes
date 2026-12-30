package base

type Items []string

func (i Items) Len() int           { return len(i) }
func (i Items) Less(a, b int) bool { return i[a] < i[b] }
func (i Items) Swap(a, b int)      { i[a], i[b] = i[b], i[a] }
func (Items) Orphan()              {}
