using Confluent.Kafka;

class MailConsumer
{
    void Listen(IConsumer<string, string> consumer, IEventBus bus, string dynamicTopic)
    {
        consumer.Subscribe("mail.welcome");
        consumer.Subscribe("^mail\\..*");
        consumer.Subscribe(dynamicTopic);
        bus.Subscribe("mail.unrelated");
    }
}
