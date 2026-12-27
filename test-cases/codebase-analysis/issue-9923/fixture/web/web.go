package web
import "example.org/app/store"
func Page(s store.Store) string { return s.Load() }
