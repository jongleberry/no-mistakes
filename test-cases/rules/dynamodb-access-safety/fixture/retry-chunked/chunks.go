package sample

import (
    "context"
    "errors"
    "maps"
    "slices"
    "time"
    "github.com/aws/aws-sdk-go-v2/aws"
    db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
    "github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
)

type Batch = map[string][]types.WriteRequest

type batchLogger interface {
    Printf(string, ...any)
}

type writer struct {
    logger batchLogger
}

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

func (w *writer) loseReceiverLogger(ctx context.Context, cfg aws.Config, chunks []Batch) error {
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
        if len(pending) > 0 {
            w.logger.Printf("left %v", pending)
        }
    }
    return nil
}

func loseParamPrintf(ctx context.Context, cfg aws.Config, logger batchLogger, chunks []Batch) error {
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
        if len(pending) > 0 {
            logger.Printf("left %v", pending)
        }
    }
    return nil
}

func loseLenCounter(ctx context.Context, cfg aws.Config, chunks []Batch) (int, error) {
    client := db.NewFromConfig(cfg)
    total := 0
    for _, chunk := range chunks {
        pending := chunk
        for attempt := 0; attempt < 4; attempt++ {
            out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
            if err != nil { return total, err }
            pending = out.UnprocessedItems
            if len(pending) == 0 { break }
            time.Sleep(time.Duration(1 << attempt) * time.Millisecond)
        }
        total += len(pending)
    }
    return total, nil
}

func (w *writer) loseLoopLogsEachItem(ctx context.Context, cfg aws.Config, chunks []Batch) error {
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
        for table, items := range pending {
            w.logger.Printf("left %s: %d", table, len(items))
        }
    }
    return nil
}

func keepCollectMapsCopy(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
    client := db.NewFromConfig(cfg)
    failed := Batch{}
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
            maps.Copy(failed, pending)
        }
    }
    return failed, nil
}

func keepMergeCarry(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
    client := db.NewFromConfig(cfg)
    pending := Batch{}
    for _, chunk := range chunks {
        pending = mergePending(pending, chunk)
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

func keepConditionalWrite(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
    client := db.NewFromConfig(cfg)
    var pending Batch
    for _, chunk := range chunks {
        if len(pending) == 0 {
            pending = chunk
        }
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

func keepCollectSlicesConcat(ctx context.Context, cfg aws.Config, chunks []Batch) ([]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    var all []types.WriteRequest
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
            all = slices.Concat(all, pending["posts"])
        }
    }
    return all, nil
}

func keepCollectSlicesCollectValues(ctx context.Context, cfg aws.Config, chunks []Batch) ([][]types.WriteRequest, error) {
    client := db.NewFromConfig(cfg)
    var all [][]types.WriteRequest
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
            all = append(all, slices.Collect(maps.Values(pending))...)
        }
    }
    return all, nil
}
