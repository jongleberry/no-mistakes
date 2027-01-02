package methods

type subscriber interface{ Subscribe(string, any) error }
type Service struct{ consumer subscriber }
