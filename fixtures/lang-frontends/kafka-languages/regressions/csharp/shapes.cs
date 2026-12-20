class Shapes
{
    void Run(
        Confluent.Kafka.IProducer<string, string> producer,
        Confluent.Kafka.IConsumer<string, string> consumer,
        Confluent.Kafka.Message<string, string> message,
        string dynamicTopic
    )
    {
        var bus = new CustomEventBus();
        producer.Produce("cs.sync", message);
        producer?.ProduceAsync(topic: "cs.named", message: message);
        producer.ProduceAsync(message: message, topic: "cs.reordered");
        producer.ProduceAsync(new Confluent.Kafka.TopicPartition(@"cs.partition", 0), message);
        producer.ProduceAsync("""cs.raw""", message);
        producer.ProduceAsync("cs.escaped\\name", message);
        producer.ProduceAsync(dynamicTopic + ".suffix", message);
        producer.ProduceAsync("cs.one_arg_only");
        bus.ProduceAsync("cs.bus_ignored", message);

        consumer.Subscribe(new[] { "cs.arr1", "cs.arr2", dynamicTopic, "^regex.*" });
        consumer.Subscribe(new string[] { "cs.typed_arr" });
        consumer.Subscribe(new List<string> { "cs.list" });
        consumer.Subscribe(["cs.coll1", "cs.coll2"]);
        consumer.Subscribe(topics: ["cs.named_topics"]);
        bus.Subscribe("cs.bus_sub_ignored");
    }
}
