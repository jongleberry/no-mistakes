package payments

func Charge(cents int) int {
    if cents < 0 {
        return 0
    }
    return cents
}
