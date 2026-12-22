package delivery

import (
    "context"
    "errors"
    "log"
    "os"
    "time"

    "github.com/aws/aws-sdk-go-v2/aws"
    db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
    "github.com/aws/aws-sdk-go-v2/service/dynamodb/types"
)

type Batch = map[string][]types.WriteRequest
var ErrRetriesExhausted = errors.New("items remain")

func keepSentinel(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return ErrRetriesExhausted
}

func loseSentinel(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return nil
}

func keepGuardedSentinel(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { return ErrRetriesExhausted }
    return nil
}

func loseGuardedSentinel(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { return nil }
    return nil
}

func keepPanic(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    panic("items remain")
}

func losePanic(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return nil
}

func keepGuardedPanic(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { panic("items remain") }
    return nil
}

func loseGuardedPanic(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { return nil }
    return nil
}

func keepFatal(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    log.Fatal("items remain")
    return nil
}

func loseFatal(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return nil
}

func keepGuardedFatal(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { log.Fatal("items remain") }
    return nil
}

func loseGuardedFatal(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { return nil }
    return nil
}

func keepFatalf(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    log.Fatalf("remaining: %d", len(pending))
    return nil
}

func loseFatalf(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return nil
}

func keepGuardedFatalf(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { log.Fatalf("remaining: %d", len(pending)) }
    return nil
}

func loseGuardedFatalf(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { return nil }
    return nil
}

func keepFatalln(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    log.Fatalln("items remain")
    return nil
}

func loseFatalln(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return nil
}

func keepGuardedFatalln(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { log.Fatalln("items remain") }
    return nil
}

func loseGuardedFatalln(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { return nil }
    return nil
}

func keepExit(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    os.Exit(1)
    return nil
}

func loseExit(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return nil
}

func keepGuardedExit(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { os.Exit(1) }
    return nil
}

func loseGuardedExit(ctx context.Context, cfg aws.Config, pending Batch) error {
    client := db.NewFromConfig(cfg)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { return nil }
    return nil
}

func keepResult(ctx context.Context, cfg aws.Config, pending Batch) (int, error) {
    client := db.NewFromConfig(cfg)
    result := len(pending)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return 0, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return result, ErrRetriesExhausted
}

func loseResult(ctx context.Context, cfg aws.Config, pending Batch) (int, error) {
    client := db.NewFromConfig(cfg)
    result := len(pending)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return 0, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return result, nil
}

func keepGuardedResult(ctx context.Context, cfg aws.Config, pending Batch) (int, error) {
    client := db.NewFromConfig(cfg)
    result := len(pending)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return 0, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { return result, ErrRetriesExhausted }
    return result, nil
}

func loseGuardedResult(ctx context.Context, cfg aws.Config, pending Batch) (int, error) {
    client := db.NewFromConfig(cfg)
    result := len(pending)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return 0, err }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { return result, nil }
    return result, nil
}

func keepFirst(ctx context.Context, cfg aws.Config, pending Batch) (err error, written int) {
    client := db.NewFromConfig(cfg)
    result := len(pending)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err, 0 }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return ErrRetriesExhausted, result
}

func loseFirst(ctx context.Context, cfg aws.Config, pending Batch) (err error, written int) {
    client := db.NewFromConfig(cfg)
    result := len(pending)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err, 0 }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return nil, result
}

func keepGuardedFirst(ctx context.Context, cfg aws.Config, pending Batch) (err error, written int) {
    client := db.NewFromConfig(cfg)
    result := len(pending)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err, 0 }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { return ErrRetriesExhausted, result }
    return nil, result
}

func loseGuardedFirst(ctx context.Context, cfg aws.Config, pending Batch) (err error, written int) {
    client := db.NewFromConfig(cfg)
    result := len(pending)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return err, 0 }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { return (nil), result }
    return (nil), result
}

func keepNoError(ctx context.Context, cfg aws.Config, pending Batch) int {
    client := db.NewFromConfig(cfg)
    result := len(pending)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return 0 }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    panic("items remain")
}

func loseNoError(ctx context.Context, cfg aws.Config, pending Batch) int {
    client := db.NewFromConfig(cfg)
    result := len(pending)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return 0 }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    return result
}

func keepGuardedNoError(ctx context.Context, cfg aws.Config, pending Batch) int {
    client := db.NewFromConfig(cfg)
    result := len(pending)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return 0 }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { panic("items remain") }
    return result
}

func loseGuardedNoError(ctx context.Context, cfg aws.Config, pending Batch) int {
    client := db.NewFromConfig(cfg)
    result := len(pending)
    for attempt := 0; attempt < 4; attempt++ {
        out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
        if err != nil { return 0 }
        pending = out.UnprocessedItems
        if len(pending) == 0 { break }
        time.Sleep(time.Millisecond)
    }
    if len(pending) > 0 { return result }
    return result
}
