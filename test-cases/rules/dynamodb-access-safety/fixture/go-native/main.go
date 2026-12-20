package jobs

import (
	"context"
	"example.org/db"
	"github.com/aws/aws-sdk-go-v2/aws"
	"github.com/aws/aws-sdk-go-v2/service/dynamodb"
	"github.com/hibiken/asynq"
)

func load(cfg aws.Config, ctx context.Context, opts asynq.RedisClientOpt) {
	store := dynamodb.NewFromConfig(cfg)
	store.Scan(ctx, &dynamodb.ScanInput{TableName: aws.String("orders")})
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("id = :id"),
		Limit:                  aws.Int32(10),
	})
	client := asynq.NewClient(opts)
	db.Within(func() {
		client.Enqueue(asynq.NewTask("mail", nil), asynq.MaxRetry(2))
		asynq.NewTask("unused", nil)
	})
	client.Enqueue(asynq.NewTask("committed", nil))
}

func unrelated(store Fake, client Fake) {
	store.Scan(ctx, &dynamodb.ScanInput{TableName: aws.String("fake")})
	db.Within(func() {
		client.Enqueue(asynq.NewTask("fake", nil))
	})
}

func more(cfg aws.Config, ctx context.Context, table string, opts asynq.RedisClientOpt) {
	client := asynq.NewClient(opts)
	db.Within(func() {
		defer client.Enqueue(asynq.NewTask("later", nil))
		client.Enqueue(asynq.NewTask(table, nil))
		client.Enqueue(makeTask())
		enqueue(makeTask())
	})
	store := dynamodb.NewFromConfig(cfg)
	store.GetItem(ctx, &dynamodb.GetItemInput{TableName: aws.String(table), ConsistentRead: aws.Bool(true)})
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:                aws.String("orders"),
		IndexName:                aws.String("missing"),
		FilterExpression:         aws.String("active = :yes"),
		ExpressionAttributeNames: map[string]string{"#id": "id"},
	})
	store.Scan(ctx, dynamicInput)
}

func shadow(cfg aws.Config, asynq Fake, dynamodb Fake) {
	store := dynamodb.NewFromConfig(cfg)
	store.Scan(ctx, dynamicInput)
	client := asynq.NewClient(opts)
	db.Within(func() {
		client.Enqueue(asynq.NewTask("shadow", nil))
	})
}

func pages(cfg aws.Config, ctx context.Context, opts asynq.RedisClientOpt) {
	store := dynamodb.NewFromConfig(cfg)
	pages := dynamodb.NewScanPaginator(store, &dynamodb.ScanInput{TableName: aws.String("orders")})
	for pages.HasMorePages() {
		pages.NextPage(ctx)
	}
	partial := dynamodb.NewQueryPaginator(store, &dynamodb.QueryInput{TableName: aws.String("orders"), KeyConditionExpression: aws.String("id = :id")})
	for partial.HasMorePages() {
		partial.NextPage(ctx)
		break
	}
	unused := dynamodb.NewScanPaginator(store, &dynamodb.ScanInput{TableName: aws.String("unused")})
	discard(unused)
	client := asynq.NewClient(opts)
	task := asynq.NewTask("bound", nil, asynq.MaxRetry(5))
	db.Within(func() {
		client.Enqueue(task, asynq.MaxRetry(1))
	})
}

func reassigned(cfg aws.Config, opts asynq.RedisClientOpt) {
	unknown := dynamodb.NewFromConfig(cfg)
	unknown = otherStore
	unknown.Scan(ctx, dynamicInput)
	client := asynq.NewClient(opts)
	task := asynq.NewTask("replaced", nil)
	task = anotherTask
	db.Within(func() {
		client.Enqueue(task)
	})
}

func noPublish(opts asynq.RedisClientOpt) {
	client := asynq.NewClient(opts)
	db.Other(func() {
		client.Enqueue(asynq.NewTask("outside", nil))
	})
	db.Within(handler)
	db.Within(func() {
		client.Close()
		wrapper.Enqueue(asynq.NewTask("wrapped", nil))
	})
}
