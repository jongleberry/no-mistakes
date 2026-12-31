package storage

import (
	"net/http"
	"syscall"
)

type Options struct{}
type Volume struct{}

func openVolume() *Volume { return &Volume{} }
func noop(int)            {}

func (r *Volume) Attach(path string, options Options) {
	r.Mount(path, options)
}

func MountAll(source, target, fstype, path string, flags uintptr, data string, volume *Volume, options Options, h http.Handler) {
	syscall.Mount(source, target, fstype, flags, data)
	volume.Mount(path, options)
	v := openVolume()
	v.Mount(path, options)
	v.Route(path, func(int) {})
	v.Group(path).Get("/ignored", noop)
	volume.Handle("/x/", http.StripPrefix("/x", h))
}
