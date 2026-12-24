package forms

const limit = 3

var (
	ready  = true
	rates  = []int{1, 2, 3}
	jobs   = make(chan int, limit)
	result any
	hits   int
)

type rule struct{ name string }

type (
	id    int
	alias = rule
)

func run(values ...int) {}
