package methods

type queue struct{}

func (q *queue) len() int { return 0 }
func (q *queue) append() {}

func sizes(items []string) []int {
	var result []int
	for _, item := range items {
		result = append(result, len(item))
	}
	return result
}
