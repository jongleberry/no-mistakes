package web
import "testing"
import "example.org/app/store"
func TestPage(t *testing.T) { _ = Page(store.Store{}) }
func TestLocal(t *testing.T) { _ = local(); _ = store.Store{}.Load() }
