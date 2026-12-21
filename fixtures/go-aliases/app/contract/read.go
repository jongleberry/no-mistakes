package contract

type Tone = rune
type Reader interface {
	Read() byte
	Draw(Tone, uint8) (int32, error)
}
