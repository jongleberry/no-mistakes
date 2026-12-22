package delivery

import (
	"context"
	"fmt"
	"github.com/aws/aws-sdk-go-v2/aws"
	db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
	"github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
	"time"
)

const maxAttempts = 4

type batch = map[string][]types.WriteRequest

func submit(ctx context.Context, cfg aws.Config, pending batch) (*db.BatchWriteItemOutput, error) {
	client := db.NewFromConfig(cfg)
	out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
	if err != nil {
		return nil, err
	}
	return out, nil
}

func first(ctx context.Context, cfg aws.Config, groups []batch) (*db.BatchWriteItemOutput, error) {
	client := db.NewFromConfig(cfg)
	for _, group := range groups {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: group})
		if err != nil {
			return nil, fmt.Errorf("write: %w", err)
		}
		return out, nil
	}
	return nil, nil
}

func flush(ctx context.Context, cfg aws.Config, groups []batch) error {
	client := db.NewFromConfig(cfg)
	for i := 0; i < len(groups); i++ {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: groups[i]})
		if err != nil {
			return err
		}
		if len(out.UnprocessedItems) > 0 {
			return fmt.Errorf("incomplete group %d", i)
		}
	}
	return nil
}

func unchecked(ctx context.Context, cfg aws.Config, groups []batch) error {
	client := db.NewFromConfig(cfg)
	for i := 0; i < len(groups); i++ {
		_, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: groups[i]})
		if err != nil {
			return err
		}
	}
	return nil
}

func drain(ctx context.Context, cfg aws.Config, pending batch) error {
	client := db.NewFromConfig(cfg)
	for i := 0; i < maxAttempts; i++ {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
		if err != nil {
			return fmt.Errorf("delivery: %w", err)
		}
		pending = out.UnprocessedItems
		if len(pending) == 0 {
			return nil
		}
		time.Sleep(time.Second)
	}
	return fmt.Errorf("delivery incomplete")
}

func lookup(ctx context.Context, cfg aws.Config, pending map[string]types.KeysAndAttributes) (map[string]types.KeysAndAttributes, error) {
	const attempts = 3
	client := db.NewFromConfig(cfg)
	for i := 0; i < attempts; i++ {
		out, err := client.BatchGetItem(ctx, &db.BatchGetItemInput{RequestItems: pending})
		if err != nil {
			return nil, err
		}
		pending = out.UnprocessedKeys
		if len(pending) == 0 {
			break
		}
		time.Sleep(time.Second)
	}
	return pending, nil
}

func configured(ctx context.Context, cfg aws.Config, pending batch, limit int) (batch, error) {
	client := db.NewFromConfig(cfg)
	for i := 0; i < limit; i++ {
		out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
		if err != nil {
			return nil, err
		}
		pending = out.UnprocessedItems
		if len(pending) == 0 {
			return nil, nil
		}
		time.Sleep(time.Second)
	}
	return pending, nil
}

func audit(ctx context.Context, cfg aws.Config, pending batch, record func(*db.BatchWriteItemOutput)) error {
	client := db.NewFromConfig(cfg)
	out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
	if err != nil {
		return err
	}
	record(out)
	return nil
}

func verify(ctx context.Context, cfg aws.Config, pending batch) error {
	client := db.NewFromConfig(cfg)
	out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
	if err != nil {
		return err
	}
	if len(out.UnprocessedItems) != 0 {
		return fmt.Errorf("incomplete delivery")
	}
	return nil
}

func relay(ctx context.Context, cfg aws.Config, pending batch, complete func()) (batch, error) {
	client := db.NewFromConfig(cfg)
	out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
	if err != nil {
		return nil, err
	}
	complete()
	return out.UnprocessedItems, nil
}
