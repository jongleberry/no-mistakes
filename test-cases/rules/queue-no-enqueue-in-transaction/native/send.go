package tiles

import (
    "context"
    "example.org/db"
    kafka "github.com/segmentio/kafka-go"
)

func publish(ctx context.Context, topic string) {
    db.Within(func() {
        kafka.NewWriter(kafka.WriterConfig{Brokers: []string{"east:9092"}, Topic: "tiles"}).WriteMessages(ctx, kafka.Message{})
        kafka.NewWriter(kafka.WriterConfig{Brokers: []string{"west:9092"}, Topic: "tiles"}).WriteMessages(ctx, kafka.Message{})
        kafka.NewWriter(kafka.WriterConfig{Brokers: []string{"east:9092"}, Topic: topic}).WriteMessages(ctx, kafka.Message{})
        defer kafka.NewWriter(kafka.WriterConfig{Brokers: []string{"east:9092"}, Topic: "later"}).WriteMessages(ctx, kafka.Message{})
        fake.WriteMessages(ctx, kafka.Message{Topic: "tiles"})
    })
}

func rejected(ctx context.Context, brokers []string) {
    db.Within(callback)
    db.Within(func() {
        kafka.NewWriter(kafka.WriterConfig{Brokers: brokers, Topic: "tiles"}).WriteMessages(ctx, kafka.Message{})
        kafka.NewWriter(kafka.WriterConfig{Brokers: []string{"east", "west"}, Topic: "tiles"}).WriteMessages(ctx, kafka.Message{})
        kafka.NewWriter(kafka.WriterConfig{Brokers: []string{"east"}, Topic: "tiles", Async: true})
        kafka.NewWriter(makeConfig()).WriteMessages(ctx, kafka.Message{})
        other.NewWriter(config).WriteMessages(ctx, kafka.Message{})
        wrapper("tiles")
    })
}

func shadow(kafka Fake) {
    db.Within(func() { kafka.NewWriter(config).WriteMessages(ctx, message) })
}

func shadowDB(db Fake) {
    db.Within(func() { kafka.NewWriter(config).WriteMessages(ctx, message) })
}
