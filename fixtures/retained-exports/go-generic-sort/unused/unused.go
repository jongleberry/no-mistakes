package unused

type unused[T any] []T

func (s unused[T]) Len() int           { return len(s) }
func (s unused[T]) Swap(i, j int)      { s[i], s[j] = s[j], s[i] }
func (s unused[T]) Less(i, j int) bool { return i < j }
