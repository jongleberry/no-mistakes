package sample

import (
    "context"
    "errors"
    "time"
    "github.com/aws/aws-sdk-go-v2/aws"
    db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
    "github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
)

type Batch = map[string][]types.WriteRequest

var errExhausted = errors.New("retries exhausted")

func keepCollect(ctx context.Context, cfg aws.Config, chunks []Batch) ([]Batch, error) {
    client := db.NewFromConfig(cfg)
    var leftovers []Batch
    for _, chunk := range chunks {
        pending := chunk
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return nil, err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
        if len(pending) > 0 {
            leftovers = append(leftovers, pending)
        }
    }
    return leftovers, nil
}

func loseFallthrough(ctx context.Context, cfg aws.Config, chunks []Batch) error {
    client := db.NewFromConfig(cfg)
    for _, chunk := range chunks {
        pending := chunk
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
    }
    return nil
}

func keepCollectMap(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
    client := db.NewFromConfig(cfg)
    failed := Batch{}
    for i := 0; i < len(chunks); i++ {
        pending := chunks[i]
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return nil, err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
        for table, items := range pending {
            failed[table] = append(failed[table], items...)
        }
    }
    return failed, nil
}

func loseIndexLoop(ctx context.Context, cfg aws.Config, chunks []Batch) error {
    client := db.NewFromConfig(cfg)
    for i := 0; i < len(chunks); i++ {
        pending := chunks[i]
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
    }
    return nil
}

func keepReturn(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
    client := db.NewFromConfig(cfg)
    for _, chunk := range chunks {
        pending := chunk
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return nil, err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
        if len(pending) > 0 { return pending, nil }
    }
    return nil, nil
}

func loseContinue(ctx context.Context, cfg aws.Config, chunks []Batch) error {
    client := db.NewFromConfig(cfg)
    for _, chunk := range chunks {
        pending := chunk
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
        if len(pending) > 0 { continue }
    }
    return nil
}

func keepEmptyContinueFail(ctx context.Context, cfg aws.Config, chunks []Batch) error {
    client := db.NewFromConfig(cfg)
    for _, chunk := range chunks {
        pending := chunk
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
        if len(pending) == 0 { continue }
        return errExhausted
    }
    return nil
}

func loseEmptyContinueFallthrough(ctx context.Context, cfg aws.Config, chunks []Batch) error {
    client := db.NewFromConfig(cfg)
    for _, chunk := range chunks {
        pending := chunk
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
        if len(pending) == 0 { continue }
    }
    return nil
}

func keepBreak(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
    client := db.NewFromConfig(cfg)
    var pending Batch
    for _, chunk := range chunks {
        pending = chunk
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return nil, err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
        if len(pending) > 0 { break }
    }
    return pending, nil
}

func loseBreak(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
    client := db.NewFromConfig(cfg)
    var pending Batch
    for _, chunk := range chunks {
        pending = chunk
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return nil, err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
        if len(pending) > 0 { break }
    }
    return nil, nil
}

func loseShadowedBreak(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
    client := db.NewFromConfig(cfg)
    var pending Batch
    for _, chunk := range chunks {
        pending := chunk
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return nil, err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
        if len(pending) > 0 { break }
    }
    return pending, nil
}

func loseOuterVarFallthrough(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
    client := db.NewFromConfig(cfg)
    var pending Batch
    for _, chunk := range chunks {
        pending = chunk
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

func keepLabeledBreak(ctx context.Context, cfg aws.Config, groups [][]Batch) (Batch, error) {
    client := db.NewFromConfig(cfg)
    var pending Batch
outer:
    for _, group := range groups {
        for _, chunk := range group {
            pending = chunk
            for attempt := 0; attempt < 4; attempt++ {
                out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
                if err != nil { return nil, err }
                pending = out.UnprocessedItems
                if len(pending) == 0 { break }
                time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
            }
            if len(pending) > 0 { break outer }
        }
    }
    return pending, nil
}

func loseLabeledContinue(ctx context.Context, cfg aws.Config, groups [][]Batch) error {
    client := db.NewFromConfig(cfg)
outer:
    for _, group := range groups {
        for _, chunk := range group {
            pending := chunk
            for attempt := 0; attempt < 4; attempt++ {
                out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
                if err != nil { return err }
                pending = out.UnprocessedItems
                if len(pending) == 0 { break }
                time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
            }
            if len(pending) > 0 { continue outer }
        }
    }
    return nil
}

func keepCarryOuter(ctx context.Context, cfg aws.Config, pending Batch) (Batch, error) {
    client := db.NewFromConfig(cfg)
    for round := 0; round < 3; round++ {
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

func loseCarryOuter(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for round := 0; round < 3; round++ {
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
    }
    return nil
}

func opaqueInLoop(ctx context.Context, cfg aws.Config, chunks []Batch) error {
    client := db.NewFromConfig(cfg)
    for _, chunk := range chunks {
        pending := chunk
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
        deliver(pending)
    }
    return nil
}

func localCollectInLoop(ctx context.Context, cfg aws.Config, chunks []Batch) error {
    client := db.NewFromConfig(cfg)
    for _, chunk := range chunks {
        var local []Batch
        pending := chunk
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
        local = append(local, pending)
        _ = local
    }
    return nil
}
