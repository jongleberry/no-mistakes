package sample

import (
    "context"
    "time"
    "math/rand"
    "github.com/aws/aws-sdk-go-v2/aws"
    db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
    "github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
)

func keepLinear(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(50 * (attempt + 1)) * time.Millisecond)
    }
    return pending, nil
}

func loseLinear(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(50 * (attempt + 1)) * time.Millisecond)
    }
    return nil, nil
}

func keepScaled(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(100 * (1 << attempt)) * time.Millisecond)
    }
    return pending, nil
}

func loseScaled(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(100 * (1 << attempt)) * time.Millisecond)
    }
    return nil, nil
}

func keepJitter(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration((1 << attempt) + rand.Intn(10) * 100) * time.Millisecond)
    }
    return pending, nil
}

func loseJitter(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration((1 << attempt) + rand.Intn(10) * 100) * time.Millisecond)
    }
    return nil, nil
}

func keepNested(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    if len(pending) > 0 {
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return nil, err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
    }
    return pending, nil
}

func loseNested(ctx context.Context, cfg aws.Config, pending map[string][]types.WriteRequest) (map[string][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    if len(pending) > 0 {
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return nil, err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
    }
    return nil, nil
}

func keepNamed(ctx context.Context, cfg aws.Config, items map[string][]types.WriteRequest) (pending map[string][]types.WriteRequest, err error) {
    client := db.NewFromConfig(cfg)
    pending = items
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
    }
    return
}

func loseNamed(ctx context.Context, cfg aws.Config, items map[string][]types.WriteRequest) (remaining map[string][]types.WriteRequest, err error) {
    client := db.NewFromConfig(cfg)
    pending := items
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
    }
    return
}

func keepGuarded(ctx context.Context, cfg aws.Config, items map[string][]types.WriteRequest) (pending map[string][]types.WriteRequest, err error) {
    client := db.NewFromConfig(cfg)
    pending = items
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
    }
    if len(pending) > 0 { return }
    return
}

func loseGuarded(ctx context.Context, cfg aws.Config, items map[string][]types.WriteRequest) (remaining map[string][]types.WriteRequest, err error) {
    client := db.NewFromConfig(cfg)
    pending := items
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
    }
    if len(pending) > 0 { return }
    return
}
