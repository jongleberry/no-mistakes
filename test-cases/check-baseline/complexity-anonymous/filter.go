package example

func Matcher() func(int) bool {
	return func(n int) bool { return n > 0 && n < 10 && n != 5 }
}
