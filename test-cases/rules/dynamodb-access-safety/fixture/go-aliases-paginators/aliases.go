package queries

import (
	"context"

	"github.com/aws/aws-sdk-go-v2/aws"
	"github.com/aws/aws-sdk-go-v2/service/dynamodb"
)

func keyAliases(
	cfg aws.Config,
	ctx context.Context,
	attrName string,
	dynKey string,
	dynNames map[string]string,
) {
	store := dynamodb.NewFromConfig(cfg)
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:                aws.String("orders"),
		KeyConditionExpression:   aws.String("#pk = :id"),
		ExpressionAttributeNames: map[string]string{"#pk": "id"},
		Limit:                    aws.Int32(10),
	})
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:                aws.String("orders"),
		KeyConditionExpression:   aws.String("#pk = :id AND #sk > :since"),
		ExpressionAttributeNames: map[string]string{"#pk": "id", "#sk": `createdAt`},
		Limit:                    aws.Int32(10),
	})
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:                aws.String("orders"),
		KeyConditionExpression:   aws.String("#status = :s"),
		ExpressionAttributeNames: map[string]string{"#status": "status"},
		Limit:                    aws.Int32(10),
	})
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:                aws.String("orders"),
		KeyConditionExpression:   aws.String("#pk = :id"),
		ExpressionAttributeNames: map[string]string{"#pk": attrName},
		Limit:                    aws.Int32(10),
	})
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:                aws.String("orders"),
		KeyConditionExpression:   aws.String("#pk = :id"),
		ExpressionAttributeNames: map[string]string{"#pk": "id", dynKey: "other"},
		Limit:                    aws.Int32(10),
	})
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:                aws.String("orders"),
		KeyConditionExpression:   aws.String("#pk = :id"),
		ExpressionAttributeNames: dynNames,
		Limit:                    aws.Int32(10),
	})
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:                aws.String("orders"),
		KeyConditionExpression:   aws.String("#pk = :id"),
		FilterExpression:         aws.String("#f = :v"),
		ExpressionAttributeNames: map[string]string{"#pk": "id", "#f": attrName},
		Limit:                    aws.Int32(10),
	})
	store.Query(ctx, &dynamodb.QueryInput{
		TableName:                aws.String("orders"),
		KeyConditionExpression:   aws.String("id = :id"),
		ExpressionAttributeNames: nil,
		Limit:                    aws.Int32(10),
	})
}
