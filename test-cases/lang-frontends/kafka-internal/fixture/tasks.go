package internaltopics

import (
	"context"

	"github.com/hibiken/asynq"
)

func register(mux *asynq.ServeMux) {
	mux.HandleFunc("__consumer_offsets", func(context.Context, *asynq.Task) error { return nil })
}
