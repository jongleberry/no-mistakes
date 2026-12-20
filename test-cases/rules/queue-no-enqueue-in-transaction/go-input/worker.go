package worker

import (
	"example.org/db"
	"github.com/hibiken/asynq"
)

func send() {
	client := asynq.NewClient(opts)
	db.Within(func() {
		client.Enqueue(asynq.NewTask("mail", nil))
	})
}
