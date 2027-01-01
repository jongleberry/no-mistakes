package demo
import (_ "embed"; "testing")
//go:embed alias/*.txt
var msg string
func TestEmbed(t *testing.T) {t.Log(msg)}
