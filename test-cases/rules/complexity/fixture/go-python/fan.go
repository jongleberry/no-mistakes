package score

type Worker struct{}

func (w *Worker) Run(ch chan int) {
    for {
        select {
        case n := <-ch:
            if n == 1 || n == 2 {
                return
            }
        default:
            return
        }
    }
}
