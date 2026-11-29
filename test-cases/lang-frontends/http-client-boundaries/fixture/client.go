package reports

import (
    "context"
    "net/http"
)

const docs = `http.Get("/docs"); http.NewRequest("GET", "/sample", nil); http.NewRequestWithContext(ctx, "GET", "/example", nil)`

func load(ctx context.Context) {
    http.Get(`/reports`)
    http.NewRequestWithContext(ctx, "GET", "/exports", nil)
}
