package delivery

import (
	"context"
	"errors"
	"github.com/aws/aws-sdk-go-v2/aws"
	db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
	"github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
	"log"
)

type batch = map[string][]types.WriteRequest

func stop(ctx context.Context, cfg aws.Config, groups []batch) error {
	client := db.NewFromConfig(cfg)
	for _, group := range groups {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: group})
		if err != nil {
			return err
		}
		if len(out.UnprocessedItems) > 0 {
			break
		}
	}
	return nil
}

func skip(ctx context.Context, cfg aws.Config, groups []batch) error {
	client := db.NewFromConfig(cfg)
	for _, group := range groups {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: group})
		if err != nil {
			return err
		}
		if len(out.UnprocessedItems) > 0 {
			continue
		}
	}
	return nil
}

func early(ctx context.Context, cfg aws.Config, groups []batch) (failure error) {
	client := db.NewFromConfig(cfg)
	for _, group := range groups {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: group})
		if err != nil {
			return err
		}
		if len(out.UnprocessedItems) > 0 {
			return
		}
	}
	return nil
}

func empty(ctx context.Context, cfg aws.Config, groups []batch) error {
	client := db.NewFromConfig(cfg)
	for _, group := range groups {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: group})
		if err != nil {
			return err
		}
		if len(out.UnprocessedItems) > 0 {
			return nil
		}
	}
	return nil
}

func failure(ctx context.Context, cfg aws.Config, groups []batch) error {
	client := db.NewFromConfig(cfg)
	for _, group := range groups {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: group})
		if err != nil {
			return err
		}
		if len(out.UnprocessedItems) > 0 {
			return errors.New("delivery incomplete")
		}
	}
	return nil
}

func forward(ctx context.Context, cfg aws.Config, groups []batch) (batch, error) {
	client := db.NewFromConfig(cfg)
	for _, group := range groups {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: group})
		if err != nil {
			return nil, err
		}
		if len(out.UnprocessedItems) > 0 {
			return out.UnprocessedItems, nil
		}
	}
	return nil, nil
}

func abort(ctx context.Context, cfg aws.Config, groups []batch) error {
	client := db.NewFromConfig(cfg)
	for _, group := range groups {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: group})
		if err != nil {
			return err
		}
		if len(out.UnprocessedItems) > 0 {
			panic("delivery incomplete")
		}
	}
	return nil
}

func record(ctx context.Context, cfg aws.Config, groups []batch) error {
	client := db.NewFromConfig(cfg)
	for _, group := range groups {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: group})
		if err != nil {
			return err
		}
		if len(out.UnprocessedItems) > 0 {
			log.Print("delivery incomplete")
		}
	}
	return nil
}

func delegate(ctx context.Context, cfg aws.Config, groups []batch, notify func(batch)) error {
	client := db.NewFromConfig(cfg)
	for _, group := range groups {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: group})
		if err != nil {
			return err
		}
		if len(out.UnprocessedItems) > 0 {
			notify(out.UnprocessedItems)
		}
	}
	return nil
}

func transform(ctx context.Context, cfg aws.Config, groups []batch, summarize func(batch) error) error {
	client := db.NewFromConfig(cfg)
	for _, group := range groups {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: group})
		if err != nil {
			return err
		}
		if len(out.UnprocessedItems) > 0 {
			return summarize(out.UnprocessedItems)
		}
	}
	return nil
}
