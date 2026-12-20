package worker

import (
	"example.org/db"
	"github.com/hibiken/asynq"
)

func send() {
	client := asynq.NewClient(opts)
	task := asynq.NewTask("digest", nil)
	db.Within(func() {
		client.Enqueue(asynq.NewTask("mail", nil))
		client.EnqueueContext(ctx, task)
		client.EnqueueContext(ctx)
		client.EnqueueContext(ctx, asynq.NewTask("notice", nil))
	})
	client.EnqueueContext(ctx, asynq.NewTask("outside", nil))
}

func sendDynamic(name string) {
	client := asynq.NewClient(opts)
	task := asynq.NewTask(name, nil)
	db.Within(func() {
		client.Enqueue(asynq.NewTask(name, nil))
		client.EnqueueContext(ctx, task)
	})
	client.Enqueue(task)
}

func sendUnknown(other Fake, name string) {
	task := asynq.NewTask(name, nil)
	db.Within(func() {
		other.Enqueue(asynq.NewTask(name, nil))
		other.EnqueueContext(ctx, task)
	})
}
