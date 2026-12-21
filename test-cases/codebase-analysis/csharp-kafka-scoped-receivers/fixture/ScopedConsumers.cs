using Confluent.Kafka;

class ScopedConsumers
{
    void ListenKafka(IConsumer<string, string> consumer)
    {
        consumer.Subscribe("orders.created");
    }

    void ListenBus(IMessageBus consumer)
    {
        consumer.Subscribe("orders.bus_only");
    }
}
