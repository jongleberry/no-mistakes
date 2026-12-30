package genericsort

import "sort"

type items[T any] []T

func (s items[T]) Len() int           { return len(s) }
func (s items[T]) Swap(i, j int)      { s[i], s[j] = s[j], s[i] }
func (s items[T]) Less(i, j int) bool { return i < j }
func (s items[T]) Unused() int        { return 0 }

func arrange() { sort.Sort(items[int]{1, 2}) }
