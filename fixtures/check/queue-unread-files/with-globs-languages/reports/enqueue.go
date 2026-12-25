package reports

import "github.com/hibiken/asynq"

func EnqueueDaily(client *asynq.Client) error {
	_, err := client.Enqueue(asynq.NewTask("report:daily", nil))
	return err
}
