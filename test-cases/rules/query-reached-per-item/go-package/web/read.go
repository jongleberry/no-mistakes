package web

func read(ids []string) {
	for _, id := range ids {
		_ = len(id)
		_ = cap(id)
		_ = max(1, 2)
		_ = min(1, 2)
	}
}
