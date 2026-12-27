package web
import "fmt"

func label(id int) string { return fmt.Sprint(id) }

func Labels(ids []int) []string {
	var out []string
	for _, id := range ids {
		out = append(out, label(id))
	}
	return out
}
