package score

func Choose(active bool) func(int) bool {
    return func(value int) bool {
        switch value {
        case 1:
            return active
        default:
            return false
        }
    }
}
