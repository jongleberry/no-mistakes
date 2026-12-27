package store_test
import "example.org/app/core"
import "testing"
type fake struct{}
func (fake) Load() string { return core.Name() }
func TestLoad(t *testing.T) { _ = fake{}.Load() }
