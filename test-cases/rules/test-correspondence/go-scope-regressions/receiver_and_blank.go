package widget

type receiverBox[A, B any] struct{}

func (box *receiverBox[ReceiverElement, _]) consume(value ReceiverElement) ReceiverElement {
	return value
}

func (box receiverBox[OtherReceiver, _]) next(value OtherReceiver) OtherReceiver {
	return value
}

var _ = use()

func use() int {
	_, actual := 1, 2
	_ = actual
	return actual
}
