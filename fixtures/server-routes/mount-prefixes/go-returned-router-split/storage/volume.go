package storage

type Options struct{}
type Volume struct{}

func openVolume() *Volume { return &Volume{} }
