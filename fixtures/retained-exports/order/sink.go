package priority

type sink interface{ Write([]byte) error }
type buffer struct{}

func (buffer) Write([]byte) error { return nil }

var _ sink = buffer{}

type token int
type decoder interface{ Decode(token) int }
type sealed interface {
	sink
	Close() error
	seal()
}

func (buffer) Decode(token) int { return 0 }
func (buffer) Close() error     { return nil }
func (buffer) seal()            {}

var _ decoder = buffer{}
var _ sealed = buffer{}
