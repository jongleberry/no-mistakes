package worker

func fetch(item string) {
	example.store.read_row(item)
}

func load(items []string, alternate func(string)) {
	var fetch, marker = alternate, 0
	_ = marker
	for _, item := range items {
		fetch(item)
	}
}

func closure(items []string, alternate func(string)) {
	_ = func() {
		fetch := alternate
		for _, item := range items {
			fetch(item)
		}
	}
	for _, item := range items {
		fetch(item)
	}
}

func modeled(items []string, alternate func(string)) {
	items.forEach(func(item string) {
		var fetch = alternate
		fetch(item)
	})
}
