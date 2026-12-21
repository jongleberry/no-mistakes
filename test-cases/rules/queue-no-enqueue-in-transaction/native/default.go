package tiles

import (
    "context"
    "example.org/db"
    "github.com/segmentio/kafka-go"
)

func submit(ctx context.Context) {
    db.Within(func(db Tx) {
        kafka.NewWriter(kafka.WriterConfig{Brokers: []string{"north:9092"}, Topic: "tiles"}).WriteMessages(ctx, kafka.Message{})
    })
}
