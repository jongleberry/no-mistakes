package jobs

import (
	"example.org/db"
	"github.com/aws/aws-sdk-go-v2/aws"
	"github.com/aws/aws-sdk-go-v2/service/dynamodb"
	"github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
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

func register() {
	store := dynamodb.NewFromConfig(cfg)
	client := asynq.NewClient(opts)
	handle(func() {
		store.Scan(ctx, &dynamodb.ScanInput{TableName: aws.String("orders")})
		go store.Scan(ctx, &dynamodb.ScanInput{TableName: aws.String("orders")})
		defer store.Scan(ctx, &dynamodb.ScanInput{TableName: aws.String("orders")})
		go func() {
			pages := dynamodb.NewScanPaginator(store, &dynamodb.ScanInput{TableName: aws.String("orders")})
			for pages.HasMorePages() {
				pages.NextPage(ctx)
			}
		}()
		db.Within(func() {
			client.Enqueue(asynq.NewTask("handler", nil))
			go client.Enqueue(asynq.NewTask("async", nil))
			defer client.Enqueue(asynq.NewTask("deferred", nil))
			later(func() { client.Enqueue(asynq.NewTask("later", nil)) })
		})
	})
}

func callbackBindings() {
	client := asynq.NewClient(opts)
	task := asynq.NewTask("outer", nil)
	db.Within(func() {
		localTask := asynq.NewTask("local", nil)
		client.Enqueue(localTask)
		localClient := asynq.NewClient(opts)
		localClient.Enqueue(task)
	})
}

func readOrders() {
	store := dynamodb.NewFromConfig(cfg)
	for range ids {
		store.GetItem(ctx, &dynamodb.GetItemInput{TableName: aws.String("orders")})
		registerCallback(func() {
			store.GetItem(ctx, &dynamodb.GetItemInput{TableName: aws.String("orders")})
		})
	}
}

func retryRead() {
	store := dynamodb.NewFromConfig(cfg)
	for attempt := 0; attempt < 3; attempt++ {
		if _, err := store.GetItem(ctx, &dynamodb.GetItemInput{TableName: aws.String("orders")}); err == nil {
			break
		}
	}
}

func readPages() {
	store := dynamodb.NewFromConfig(cfg)
	var cursor map[string]types.AttributeValue
	for page := 0; page < 5; page++ {
		out, err := store.Query(ctx, &dynamodb.QueryInput{
			TableName:              aws.String("orders"),
			KeyConditionExpression: aws.String("id = :id"),
			Limit:                  aws.Int32(10),
			ExclusiveStartKey:      cursor,
		})
		if err != nil || len(out.LastEvaluatedKey) == 0 {
			break
		}
		cursor = out.LastEvaluatedKey
	}
}

func independent() {
	if ready {
		client := dynamodb.NewFromConfig(cfg)
		for _, err := client.GetItem(ctx, &dynamodb.GetItemInput{TableName: aws.String(`orders`)}); err != nil; {
			break
		}
	} else {
		client := asynq.NewClient(opts)
		db.Within(func() {
			client.Enqueue(asynq.NewTask(`mail`, nil))
		})
	}
}
