package orders

import (
	"context"

	"github.com/aws/aws-sdk-go-v2/aws"
	"github.com/aws/aws-sdk-go-v2/service/dynamodb"
)

func literal(cfg aws.Config, ctx context.Context) {
	store := dynamodb.NewFromConfig(cfg)
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("pk = :pk"),
		FilterExpression:       aws.String("active = :yes"),
	})
}

func parameter(cfg aws.Config, ctx context.Context, filter string) {
	store := dynamodb.NewFromConfig(cfg)
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("pk = :pk"),
		FilterExpression:       aws.String(filter),
	})
}

func pointer(cfg aws.Config, ctx context.Context, filter *string) {
	store := dynamodb.NewFromConfig(cfg)
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("pk = :pk"),
		FilterExpression:       filter,
	})
}

func expressionBuilder(cfg aws.Config, ctx context.Context, expr Expression) {
	store := dynamodb.NewFromConfig(cfg)
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("pk = :pk"),
		FilterExpression:       expr.Filter(),
	})
}

func paginator(cfg aws.Config, ctx context.Context, filter *string) {
	store := dynamodb.NewFromConfig(cfg)
	pages := dynamodb.NewQueryPaginator(store, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("pk = :pk"),
		FilterExpression:       filter,
	})
	for pages.HasMorePages() {
		pages.NextPage(ctx)
	}
}

func cleanNil(cfg aws.Config, ctx context.Context) {
	store := dynamodb.NewFromConfig(cfg)
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("pk = :pk"),
		FilterExpression:       nil,
	})
}

func cleanNoFilter(cfg aws.Config, ctx context.Context) {
	store := dynamodb.NewFromConfig(cfg)
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("pk = :pk"),
	})
}

func cleanSortKey(cfg aws.Config, ctx context.Context, filter *string) {
	store := dynamodb.NewFromConfig(cfg)
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("pk = :pk AND sk > :sk"),
		FilterExpression:       filter,
	})
}

func cleanUnknownKeyCondition(cfg aws.Config, ctx context.Context, condition, filter *string) {
	store := dynamodb.NewFromConfig(cfg)
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: condition,
		FilterExpression:       filter,
	})
}

func scan(cfg aws.Config, ctx context.Context, filter *string) {
	store := dynamodb.NewFromConfig(cfg)
	store.Scan(ctx, &dynamodb.ScanInput{
		TableName:        aws.String("orders"),
		FilterExpression: filter,
	})
}
