package worker

func load(items []string) {
	for _, item := range items {
		example.store.client.query(item)
		example.store.client.write_row(item)
	}
}
