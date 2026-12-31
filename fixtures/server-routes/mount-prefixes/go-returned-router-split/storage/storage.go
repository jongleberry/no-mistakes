package storage

func MountDisk(path string, opts Options) {
	v := openVolume()
	v.Mount(path, opts)
}
