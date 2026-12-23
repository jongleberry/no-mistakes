package clock

func ticks() int64 { return read("/proc/uptime") }

func read(path string) int64 { return int64(len(path)) }
