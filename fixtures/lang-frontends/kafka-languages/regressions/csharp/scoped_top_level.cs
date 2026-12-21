using Confluent.Kafka;

IConsumer<string, string> consumer = CreateConsumer();
consumer.Subscribe("cs.toplevel.kafka");

void ShadowInLocalFn(IMessageBus consumer)
{
    consumer.Subscribe("cs.toplevel.local_bus");
}

ShadowInLocalFn(CreateBus());
