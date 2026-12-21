package sample

import (
    "context"
    "time"
    "github.com/aws/aws-sdk-go-v2/aws"
    db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
    "github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
)

func drain(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest) error {
    client := db.NewFromConfig(cfg)
    for i := 0; i < 4; i++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(2 * time.Second)
    }
    return nil
}

func unsafe(ctx context.Context, cfg aws.Config, pending map[string]types.KeysAndAttributes, skip bool) {
    client := db.NewFromConfig(cfg)
    client.BatchGetItem(ctx, &db.BatchGetItemInput{RequestItems: pending})
    for i := 0; i < 4; i++ {
        _, _ = client.BatchGetItem(ctx, &db.BatchGetItemInput{RequestItems: pending})
        time.Sleep(time.Second)
    }
    for len(pending) > 0 {
        out, _ := client.BatchGetItem(ctx, &db.BatchGetItemInput{RequestItems: pending})
        pending = out.UnprocessedKeys
        time.Sleep(time.Second)
    }
    for i := 0; i < 4; i++ {
        out, _ := client.BatchGetItem(ctx, &db.BatchGetItemInput{RequestItems: pending})
        pending = out.UnprocessedKeys
        if skip { continue }
        time.Sleep(time.Second)
    }
    client.PutItem(ctx, &db.PutItemInput{TableName: aws.String("samples")})
    client.UpdateItem(ctx, &db.UpdateItemInput{TableName: aws.String("samples")})
    client.DeleteItem(ctx, &db.DeleteItemInput{TableName: aws.String("samples")})
    client.TransactGetItems(ctx, &db.TransactGetItemsInput{TransactItems: []types.TransactGetItem{
        {Get: &types.Get{TableName: aws.String("samples")}},
        {Get: &types.Get{TableName: aws.String("records")}},
    }})
}

func write(ctx context.Context, cfg aws.Config) {
    client := db.NewFromConfig(cfg)
    client.TransactWriteItems(ctx, &db.TransactWriteItemsInput{TransactItems: []types.TransactWriteItem{
        {Delete: &types.Delete{TableName: aws.String("samples"), Key: map[string]types.AttributeValue{"id": &types.AttributeValueMemberS{Value: "alpha"}}}},
        {Delete: &types.Delete{TableName: aws.String("samples"), Key: map[string]types.AttributeValue{"id": &types.AttributeValueMemberS{Value: "alpha"}}}},
    }})
    client.PutItem(ctx, &db.PutItemInput{TableName: aws.String("samples"), Item: map[string]types.AttributeValue{"id": &types.AttributeValueMemberS{Value: "beta"}, "expires": &types.AttributeValueMemberN{Value: "42"}}})
    client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: map[string][]types.WriteRequest{"samples": {{}, {}}}})
    client.BatchGetItem(ctx, &db.BatchGetItemInput{RequestItems: map[string]types.KeysAndAttributes{"samples": {Keys: []map[string]types.AttributeValue{{}}}}})
}

func forward(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest) (*db.BatchWriteItemOutput, error) {
    client := db.NewFromConfig(cfg)
    return client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
}

func split(ctx context.Context, cfg aws.Config, groups []map[string][]types.WriteRequest) (*db.BatchWriteItemOutput, error) {
    client := db.NewFromConfig(cfg)
    for _, group := range groups {
        _, _ = client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: group})
    }
    out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: groups[0]})
    return out, err
}
