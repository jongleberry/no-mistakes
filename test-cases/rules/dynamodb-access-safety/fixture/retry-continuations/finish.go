package sample

import (
    "context"
    "time"
    "log"
    "fmt"
    "github.com/aws/aws-sdk-go-v2/aws"
    db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
    "github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
)


type Batch = map[string][]types.WriteRequest
const baseMS = 100

func loseLiteral(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return "ok", nil
}

func keepLiteral(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return pending, nil
}

func loseContainer(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return map[string]bool{"ok": true}, nil
}

func keepContainer(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return pending, nil
}

func loseVariable(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    status := "ok"
    return status, nil
}

func keepVariable(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    status := "ok"
    log.Print(status)
    return pending, nil
}

func loseLog(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    log.Print("done")
}

func keepLog(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    log.Print("done")
    return pending, nil
}

func loseBranch(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if verbose { log.Print("done") }
}

func keepBranch(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if verbose { log.Print("done") }
    return pending, nil
}

func loseConstant(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(baseMS * time.Millisecond << attempt)
    }
    return nil, nil
}

func keepConstant(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(baseMS * time.Millisecond << attempt)
    }
    return pending, nil
}

func loseCall(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    count := len([]int{})
    return fmt.Sprint(count), nil
}

func keepCall(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    count := len([]int{})
    log.Print(count)
    return pending, nil
}

func loseSplit(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if verbose { return true, nil }
    return pending, nil
}

func keepSplit(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if verbose { return pending, nil }
    return pending, nil
}

func delegate(ctx context.Context, cfg aws.Config, pending Batch, verbose bool) (any, error) {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return nil, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    rest := pending
    return deliver(rest), nil
}

func captured(ctx context.Context, cfg aws.Config, pending Batch) (Batch, error) {
    client := db.NewFromConfig(cfg)
    err := run(func() error {
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Millisecond)
        }
        return nil
    })
    return pending, err
}

func shadowed(ctx context.Context, cfg aws.Config, items Batch) (pending Batch, err error) {
    client := db.NewFromConfig(cfg)
    {
        pending := items
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return nil, err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Millisecond)
        }
    }
    return
}

func forwarded(ctx context.Context, cfg aws.Config, items Batch) (pending Batch, err error) {
    client := db.NewFromConfig(cfg)
    {
        pending = items
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return nil, err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Millisecond)
        }
    }
    return
}

func reused(ctx context.Context, cfg aws.Config, items Batch) (pending Batch, err error) {
    client := db.NewFromConfig(cfg)
    pending, count := items, len(items)
    log.Printf("writing %d tables", count)
    {
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return nil, err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Millisecond)
        }
    }
    return
}
