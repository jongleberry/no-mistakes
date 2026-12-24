package names

type bounds struct{ Max int }

func field(b bounds) int {
	return b.Max
}
