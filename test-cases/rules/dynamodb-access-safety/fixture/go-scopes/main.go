package jobs

import (
	"example.org/db"
	"github.com/aws/aws-sdk-go-v2/aws"
	"github.com/aws/aws-sdk-go-v2/service/dynamodb"
	"github.com/hibiken/asynq"
	"github.com/jackc/pgx/v5"
	"gopkg.in/unit.v2"
)

type worker struct{}

func (w worker) run() error {
	if ready {
		var store = dynamodb.NewFromConfig(cfg)
		for active {
			store.Scan(ctx, &dynamodb.ScanInput{TableName: aws.String("orders")})
		}
		var pages = dynamodb.NewScanPaginator(store, &dynamodb.ScanInput{TableName: aws.String("orders")})
		for pages.HasMorePages() {
			_, err := pages.NextPage(ctx)
		}
	}
	var client = asynq.NewClient(opts)
	switch task := asynq.NewTask("mail", nil); state {
	case pending:
		return db.Within(func() {
			if _, err := client.Enqueue(task); err != nil {
				panic(err)
			}
			defer client.Enqueue(task)
			later(func() { client.Enqueue(task) })
		})
	}
	return pgx.BeginFunc(ctx, pool, func(tx pgx.Tx) error {
		if active {
			client.Enqueue(asynq.NewTask("notify", nil))
		}
		return nil
	})
}

func submit() {
	client := asynq.NewClient(opts)
	unit.Within(func() { client.Enqueue(asynq.NewTask("sync", nil)) })
}

func conditional() {
	store := dynamodb.NewFromConfig(cfg)
	pages := dynamodb.NewScanPaginator(store, &dynamodb.ScanInput{TableName: aws.String("orders")})
	for pages.HasMorePages() {
		if _, err := pages.NextPage(ctx); err != nil {
			break
		}
	}
}
