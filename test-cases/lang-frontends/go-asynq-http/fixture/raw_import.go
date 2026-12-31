package asynqhttp

import `github.com/hibiken/asynq`

func EnqueueDelegated() *asynq.Task {
	return asynq.NewTask("mail:delegated", nil)
}
