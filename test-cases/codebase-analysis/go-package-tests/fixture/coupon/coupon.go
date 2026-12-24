package coupon

func Apply(cents int) int { return cents - discount(cents) }
