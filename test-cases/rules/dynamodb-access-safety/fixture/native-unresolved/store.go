package archive

import (
	"context"
	"github.com/aws/aws-sdk-go-v2/aws"
	db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
	"github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
)

type cache struct{ values map[string]string }

func (c *cache) PutItem(ctx context.Context, value string)    { c.values[value] = value }
func (c *cache) DeleteItem(ctx context.Context, value string) { delete(c.values, value) }

func save(ctx context.Context, cfg aws.Config, input *db.PutItemInput, local *cache) error {
	client := db.NewFromConfig(cfg)
	local.PutItem(ctx, "receipt")
	staging := &cache{values: make(map[string]string)}
	staging.DeleteItem(ctx, "archive")
	_, err := client.PutItem(ctx, input)
	return err
}

func insert(ctx context.Context, cfg aws.Config, ref string) error {
	client := db.NewFromConfig(cfg)
	_, err := client.PutItem(ctx, &db.PutItemInput{
		TableName: aws.String("receipts"),
		Item:      map[string]types.AttributeValue{"ref": &types.AttributeValueMemberS{Value: ref}},
	})
	return err
}

func remove(ctx context.Context, client *db.Client, key map[string]types.AttributeValue) error {
	_, err := client.DeleteItem(ctx, &db.DeleteItemInput{TableName: aws.String("receipts"), Key: key})
	return err
}

func deliver(ctx context.Context, cfg aws.Config, request *db.BatchWriteItemInput) (*db.BatchWriteItemOutput, error) {
	client := db.NewFromConfig(cfg)
	return client.BatchWriteItem(ctx, request)
}

func commit(ctx context.Context, cfg aws.Config, request *db.TransactWriteItemsInput) error {
	client := db.NewFromConfig(cfg)
	_, err := client.TransactWriteItems(ctx, request)
	return err
}
