package receipts

import (
	"context"
	"github.com/aws/aws-sdk-go-v2/aws"
	db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
	"github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
)

func read(ctx context.Context, cfg aws.Config, ref string) (*db.GetItemOutput, error) {
	client := db.NewFromConfig(cfg)
	return client.GetItem(ctx, &db.GetItemInput{
		TableName: aws.String("receipts"),
		Key:       map[string]types.AttributeValue{"ref": &types.AttributeValueMemberS{Value: ref}},
	})
}

func save(ctx context.Context, cfg aws.Config, ref string) error {
	client := db.NewFromConfig(cfg)
	_, err := client.PutItem(ctx, &db.PutItemInput{
		TableName: aws.String("receipts"),
		Item:      map[string]types.AttributeValue{"ref": &types.AttributeValueMemberS{Value: ref}},
	})
	return err
}

func readTenant(ctx context.Context, cfg aws.Config, tenant, ref string) (*db.GetItemOutput, error) {
	client := db.NewFromConfig(cfg)
	return client.GetItem(ctx, &db.GetItemInput{
		TableName: aws.String("receipts"),
		Key: map[string]types.AttributeValue{
			"ref":      &types.AttributeValueMemberS{Value: ref},
			"tenantId": &types.AttributeValueMemberS{Value: tenant},
		},
	})
}

func saveTenant(ctx context.Context, cfg aws.Config, tenant, ref, expiry string) error {
	client := db.NewFromConfig(cfg)
	_, err := client.PutItem(ctx, &db.PutItemInput{
		TableName: aws.String("receipts"),
		Item: map[string]types.AttributeValue{
			"ref":       &types.AttributeValueMemberS{Value: ref},
			"tenantId":  &types.AttributeValueMemberS{Value: tenant},
			"expiresAt": &types.AttributeValueMemberN{Value: expiry},
		},
	})
	return err
}
