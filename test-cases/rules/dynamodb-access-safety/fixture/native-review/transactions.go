package delivery

import (
	"context"
	"github.com/aws/aws-sdk-go-v2/aws"
	db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
	"github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
)

func duplicateNumber(ctx context.Context, cfg aws.Config) error {
	client := db.NewFromConfig(cfg)
	_, err := client.TransactWriteItems(ctx, &db.TransactWriteItemsInput{
		TransactItems: []types.TransactWriteItem{
			{Delete: &types.Delete{TableName: aws.String("receipts"), Key: map[string]types.AttributeValue{
				"id": &types.AttributeValueMemberN{Value: "1"},
			}}},
			{Delete: &types.Delete{TableName: aws.String("receipts"), Key: map[string]types.AttributeValue{
				"id": &types.AttributeValueMemberN{Value: "1"},
			}}},
		},
	})
	return err
}

func differentTypes(ctx context.Context, cfg aws.Config) error {
	client := db.NewFromConfig(cfg)
	_, err := client.TransactWriteItems(ctx, &db.TransactWriteItemsInput{
		TransactItems: []types.TransactWriteItem{
			{Delete: &types.Delete{TableName: aws.String("receipts"), Key: map[string]types.AttributeValue{
				"id": &types.AttributeValueMemberS{Value: "1"},
			}}},
			{Delete: &types.Delete{TableName: aws.String("receipts"), Key: map[string]types.AttributeValue{
				"id": &types.AttributeValueMemberN{Value: "1"},
			}}},
		},
	})
	return err
}

func duplicateComposite(ctx context.Context, cfg aws.Config) error {
	client := db.NewFromConfig(cfg)
	_, err := client.TransactWriteItems(ctx, &db.TransactWriteItemsInput{
		TransactItems: []types.TransactWriteItem{
			{Delete: &types.Delete{TableName: aws.String("receipts"), Key: map[string]types.AttributeValue{
				"account": &types.AttributeValueMemberN{Value: "37"},
				"id":      &types.AttributeValueMemberS{Value: "invoice"},
			}}},
			{Delete: &types.Delete{TableName: aws.String("receipts"), Key: map[string]types.AttributeValue{
				"account": &types.AttributeValueMemberN{Value: "37"},
				"id":      &types.AttributeValueMemberS{Value: "invoice"},
			}}},
		},
	})
	return err
}

func differentDocuments(ctx context.Context, cfg aws.Config) error {
	client := db.NewFromConfig(cfg)
	_, err := client.TransactWriteItems(ctx, &db.TransactWriteItemsInput{
		TransactItems: []types.TransactWriteItem{
			{Delete: &types.Delete{TableName: aws.String("receipts"), Key: map[string]types.AttributeValue{
				"account": &types.AttributeValueMemberN{Value: "37"},
				"id":      &types.AttributeValueMemberS{Value: "invoice"},
			}}},
			{Delete: &types.Delete{TableName: aws.String("receipts"), Key: map[string]types.AttributeValue{
				"account": &types.AttributeValueMemberN{Value: "37"},
				"id":      &types.AttributeValueMemberS{Value: "refund"},
			}}},
		},
	})
	return err
}

func duplicateBinary(ctx context.Context, cfg aws.Config) error {
	client := db.NewFromConfig(cfg)
	_, err := client.TransactWriteItems(ctx, &db.TransactWriteItemsInput{
		TransactItems: []types.TransactWriteItem{
			{Delete: &types.Delete{TableName: aws.String("receipts"), Key: map[string]types.AttributeValue{
				"id": &types.AttributeValueMemberB{Value: []byte("abc")},
			}}},
			{Delete: &types.Delete{TableName: aws.String("receipts"), Key: map[string]types.AttributeValue{
				"id": &types.AttributeValueMemberB{Value: []byte{97, 98, 99}},
			}}},
		},
	})
	return err
}

func differentBinary(ctx context.Context, cfg aws.Config) error {
	client := db.NewFromConfig(cfg)
	_, err := client.TransactWriteItems(ctx, &db.TransactWriteItemsInput{
		TransactItems: []types.TransactWriteItem{
			{Delete: &types.Delete{TableName: aws.String("receipts"), Key: map[string]types.AttributeValue{
				"id": &types.AttributeValueMemberB{Value: []byte("abc")},
			}}},
			{Delete: &types.Delete{TableName: aws.String("receipts"), Key: map[string]types.AttributeValue{
				"id": &types.AttributeValueMemberB{Value: []byte("def")},
			}}},
		},
	})
	return err
}
