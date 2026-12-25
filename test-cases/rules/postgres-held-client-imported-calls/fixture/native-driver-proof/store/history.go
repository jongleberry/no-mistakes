package store

type History struct {
	entries []string
}

func (h *History) Begin(name string) error {
	h.entries = append(h.entries, name)
	return nil
}
