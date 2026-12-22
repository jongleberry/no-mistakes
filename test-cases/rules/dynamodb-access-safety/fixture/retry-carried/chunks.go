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

var errExhausted = errors.New("retries exhausted")

var packageLast Batch

func loseLast(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var last Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			last = pending
		}
	}
	return nil, nil
}

func loseLastCopy(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var last Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			last = maps.Clone(pending)
		}
	}
	return last, nil
}

func loseLastAfterContinue(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var last Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) == 0 {
			continue
		}
		last = pending
	}
	return nil, nil
}

func keepConcat(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var failed []types.WriteRequest
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			failed = slices.Concat(failed, pending["orders"])
		}
	}
	return Batch{"orders": failed}, nil
}

func keepLastThenBreak(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var last Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			last = pending
			break
		}
	}
	return last, nil
}

func keepLastThenFail(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var last Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			last = pending
			return last, errExhausted
		}
	}
	return nil, nil
}

func keepLastCheckedAfter(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var last Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			last = pending
		}
	}
	if last != nil {
		return nil, errExhausted
	}
	return nil, nil
}

func keepLastAppended(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var last Batch
	var saved []Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			last = pending
			saved = append(saved, last)
		}
	}
	return saved[0], nil
}

func keepSlotIntoNextChunk(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var carry Batch
	for i, chunk := range chunks {
		_ = i
		pending := maps.Clone(chunk)
		maps.Copy(pending, carry)
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		carry = pending
	}
	return carry, nil
}

func keepFirstOrAppend(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var first Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			if first == nil {
				first = pending
			} else {
				first["orders"] = append(first["orders"], pending["orders"]...)
			}
		}
	}
	return first, nil
}

func keepKeyed(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	failed := map[int]Batch{}
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			failed[i] = pending
		}
	}
	return failed[0], nil
}

func keepFieldUntracked(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	result := struct{ last Batch }{}
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			result.last = pending
		}
	}
	return result.last, nil
}

func opaqueLastWrapped(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var last Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			last = wrap(pending)
		}
	}
	return nil, nil
}

func loseFirstOnly(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var first Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			if first == nil {
				first = pending
			}
		}
	}
	return first, nil
}

func opaqueFirstOrLog(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var first Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			if first == nil {
				first = pending
			} else {
				audit(pending)
			}
		}
	}
	return first, nil
}

func loseLastParen(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var last Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			last = (pending)
		}
	}
	return nil, nil
}

func keepLastSwitched(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var last Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			last = pending
		}
	}
	switch {
	case last != nil:
		return nil, errExhausted
	}
	return nil, nil
}

func keepLastThenPanic(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	var last Batch
	for i, chunk := range chunks {
		_ = i
		pending := chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		if len(pending) > 0 {
			last = pending
			panic("exhausted")
		}
	}
	return nil, nil
}

func keepMergedTemp(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		merged := maps.Clone(pending)
		maps.Copy(merged, chunk)
		pending = merged
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func keepTwoTemps(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		first := maps.Clone(pending)
		second := first
		pending = second
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func keepAppendTemp(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		items := append(chunk["orders"], pending["orders"]...)
		pending = Batch{"orders": items}
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func keepVarTemp(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		var merged = Batch{"orders": slices.Concat(pending["orders"], chunk["orders"])}
		pending = merged
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func keepCopyLoop(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		merged := Batch{}
		for table, items := range pending {
			merged[table] = items
		}
		for table, items := range chunk {
			merged[table] = append(merged[table], items...)
		}
		pending = merged
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func keepConditionalMerge(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		merged := chunk
		if len(pending) > 0 {
			merged = pending
		}
		pending = merged
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func opaqueHelperMerge(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		merged := combine(pending, chunk)
		pending = merged
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func opaqueMultiReturn(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		merged, ok := combine(pending, chunk)
		_ = ok
		pending = merged
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func keepSwitchMerge(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		merged := chunk
		switch {
		case len(chunk) == 0:
			merged = pending
		default:
			maps.Copy(merged, pending)
		}
		pending = merged
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func keepCopyBuiltin(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		items := make([]types.WriteRequest, len(pending["orders"]))
		copy(items, pending["orders"])
		pending = Batch{"orders": items}
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func loseHelperMutates(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		mergeInto(chunk, pending)
		pending = chunk
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func loseCountOnly(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		size := len(pending)
		pending = sized(chunk, size)
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func loseTempOverwritten(ctx context.Context, cfg aws.Config, chunks []Batch) (Batch, error) {
	client := db.NewFromConfig(cfg)
	pending := Batch{}
	for _, chunk := range chunks {
		merged := maps.Clone(pending)
		merged = maps.Clone(chunk)
		pending = merged
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
	}
	return pending, nil
}

func keepQueue(ctx context.Context, cfg aws.Config, queue []types.WriteRequest) (Batch, error) {
	client := db.NewFromConfig(cfg)
	for len(queue) > 0 {
		size := min(25, len(queue))
		rest := queue[size:]
		_ = rest
		pending := Batch{"orders": queue[:size]}
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		queue = append(rest, pending["orders"]...)
	}
	return nil, nil
}

func keepQueueOnly(ctx context.Context, cfg aws.Config, queue []types.WriteRequest) (Batch, error) {
	client := db.NewFromConfig(cfg)
	for len(queue) > 0 {
		size := min(25, len(queue))
		rest := queue[size:]
		_ = rest
		pending := Batch{"orders": queue[:size]}
		for attempt := 0; attempt < 4; attempt++ {
			out, err := client.BatchWriteItem(ctx, &db.BatchWriteItemInput{RequestItems: pending})
			if err != nil {
				return nil, err
			}
			pending = out.UnprocessedItems
			if len(pending) == 0 {
				break
			}
			time.Sleep(time.Duration(1<<attempt) * time.Millisecond)
		}
		queue = pending["orders"]
	}
	return nil, nil
}
