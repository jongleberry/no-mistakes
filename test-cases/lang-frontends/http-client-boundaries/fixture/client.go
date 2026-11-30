package reports

import (
	"context"
	"net/http"

	"github.com/hibiken/asynq"
)

const docs = `http.Get("/docs"); http.NewRequest("GET", "/sample", nil); http.NewRequestWithContext(ctx, "GET", "/example", nil)`

const serverDocs = `
// asynq.NewTask("ghost:task", nil)
mux.HandleFunc("ghost:task", HiddenQueue)
http.HandleFunc("/docs-example", HiddenRoute)
import ("example.invalid/ghost")
`

func register(mux *asynq.ServeMux) {
	asynq.NewTask("mail:welcome", nil)
	mux.HandleFunc("mail:welcome", Welcome)
	http.HandleFunc(`/ready`, Ready)
}

func load(ctx context.Context) {
	http.Get(`/reports`)
	http.NewRequestWithContext(ctx, "GET", "/exports", nil)
}

const truncatedTaskExample = `// asynq.NewTask("`

func enqueueAfterDocumentation() {
	asynq.NewTask("mail:retry", nil)
}
