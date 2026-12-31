package asynqhttp

import (
	"context"
	"net/http"

	"github.com/hibiken/asynq"
)

func RegisterMixed(httpMux *http.ServeMux, taskMux *asynq.ServeMux) {
	httpMux.HandleFunc("POST /items", func(w http.ResponseWriter, r *http.Request) {})
	httpMux.HandleFunc("GET example.com/items", func(w http.ResponseWriter, r *http.Request) {})
	taskMux.HandleFunc(`mail:welcome`, handleWelcome)
	taskMux.HandleFunc("mail/welcome", handleWelcome)
}

func EnqueueWelcome() []*asynq.Task {
	return []*asynq.Task{
		asynq.NewTask(`mail:welcome`, nil),
		asynq.NewTask("mail/welcome", nil),
	}
}

func handleWelcome(ctx context.Context, task *asynq.Task) error {
	return nil
}
