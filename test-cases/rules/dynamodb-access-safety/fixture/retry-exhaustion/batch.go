package sample

import (
    "context"
    "time"
    "math/rand"
    "github.com/aws/aws-sdk-go-v2/aws"
    db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
    "github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
)


func dropped(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest, delay time.Duration) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
    }
    return nil, nil
}

func returned(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest, delay time.Duration) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
    }
    return pending, nil
}

func unknownDelay(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest, delay time.Duration) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(delay)
    }
    return pending, nil
}

func lateReturn(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest, delay time.Duration) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(1 << attempt + rand.Intn(10)) * time.Millisecond)
    }
    _ = ctx
    return pending, nil
}

func checked(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest, delay time.Duration) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
    }
    _ = ctx
    if len(pending) > 0 { return pending, nil }
    return nil, nil
}

func otherCounter(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest, delay time.Duration) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(1 << delay) * time.Millisecond)
    }
    return pending, nil
}

func opaque(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest, delay time.Duration) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
    }
    return deliver(pending)
}

func unknownJitter(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest, delay time.Duration) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond << attempt + delay)
    }
    return pending, nil
}

func dropAtEnd(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest, delay time.Duration) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
    }

}

func forward(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest) (*db.BatchWriteItemOutput, error) {
    client := db.NewFromConfig(cfg)
    var out *db.BatchWriteItemOutput
    var err error
    for attempt := 0; attempt < 4; attempt++ {
        out, err = client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond << attempt)
    }
    _ = ctx
    return out, nil
}
