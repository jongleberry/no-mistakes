package contract

type Reader interface {
	Read() int
	Mark(x, y string) bool
}
