package greet

func Greet() string {
	return "hello"
}

func Unused() string {
	return "unused"
}

var _ Grouped

type (
	Grouped struct{}
)
