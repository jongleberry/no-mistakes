package widget

func receiveTest(ch chan int) {
	select {
	case receive = <-ch:
	}
}
