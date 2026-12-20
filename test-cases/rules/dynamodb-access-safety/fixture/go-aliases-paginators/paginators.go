package queries

import (
	"context"

	"github.com/aws/aws-sdk-go-v2/aws"
	"github.com/aws/aws-sdk-go-v2/service/dynamodb"
)

func unboundedWithBody(cfg aws.Config, ctx context.Context) (int, error) {
	store := dynamodb.NewFromConfig(cfg)
	pages := dynamodb.NewQueryPaginator(store, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("id = :id"),
	})
	total := 0
	for pages.HasMorePages() {
		page, err := pages.NextPage(ctx)
		if err != nil {
			return 0, err
		}
		total += len(page.Items)
	}
	return total, nil
}

func unboundedWithInnerBreakAndClosure(cfg aws.Config, ctx context.Context) error {
	store := dynamodb.NewFromConfig(cfg)
	pages := dynamodb.NewQueryPaginator(store, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("id = :id"),
	})
	for pages.HasMorePages() {
		page, err := pages.NextPage(ctx)
		if nil != err {
			return err
		}
		for _, item := range page.Items {
			if item == nil {
				break
			}
			consume(func() int { return len(item) })
		}
	}
	return nil
}

func boundedByCount(cfg aws.Config, ctx context.Context) error {
	store := dynamodb.NewFromConfig(cfg)
	pages := dynamodb.NewQueryPaginator(store, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("id = :id"),
	})
	count := 0
	for pages.HasMorePages() {
		page, err := pages.NextPage(ctx)
		if err != nil {
			return err
		}
		count += len(page.Items)
		if count >= 50 {
			break
		}
	}
	return nil
}

func boundedByEarlyReturn(cfg aws.Config, ctx context.Context) (any, error) {
	store := dynamodb.NewFromConfig(cfg)
	pages := dynamodb.NewQueryPaginator(store, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("id = :id"),
	})
	for pages.HasMorePages() {
		page, err := pages.NextPage(ctx)
		if err != nil {
			return nil, err
		}
		for _, item := range page.Items {
			if match(item) {
				return item, nil
			}
		}
	}
	return nil, nil
}

func boundedByLabeledBreakAndElse(cfg aws.Config, ctx context.Context) error {
	store := dynamodb.NewFromConfig(cfg)
	labeled := dynamodb.NewQueryPaginator(store, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("id = :id"),
	})
outer:
	for labeled.HasMorePages() {
		page, err := labeled.NextPage(ctx)
		if err != nil {
			return err
		}
		for _, item := range page.Items {
			if match(item) {
				break outer
			}
		}
	}
	elseBreak := dynamodb.NewQueryPaginator(store, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("id = :id"),
	})
	for elseBreak.HasMorePages() {
		page, err := elseBreak.NextPage(ctx)
		if err != nil {
			return err
		} else {
			consume(page)
			break
		}
	}
	return nil
}

func boundedByGotoAndConditional(cfg aws.Config, ctx context.Context, ready bool) {
	store := dynamodb.NewFromConfig(cfg)
	withGoto := dynamodb.NewQueryPaginator(store, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("id = :id"),
	})
	for withGoto.HasMorePages() {
		withGoto.NextPage(ctx)
		goto done
	}
done:
	cond := dynamodb.NewQueryPaginator(store, &dynamodb.QueryInput{
		TableName:              aws.String("orders"),
		KeyConditionExpression: aws.String("id = :id"),
	})
	for cond.HasMorePages() {
		if ready {
			cond.NextPage(ctx)
		}
	}
}
