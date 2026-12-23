package clock

func ticks() int64 { return read(10) }

func read(count int64) int64 { return count * 2 }
