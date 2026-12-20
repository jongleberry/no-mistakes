using Confluent.Kafka;

class MailProducer
{
    Task Send(IProducer<string, string> producer, IEventBus bus, Message<string, string> message, string env)
    {
        producer.ProduceAsync("mail.welcome", message);
        producer.ProduceAsync($"mail.{env}", message);
        producer.ProduceAsync(env, message);
        bus.ProduceAsync("mail.unrelated", message);
        return Task.CompletedTask;
    }
}
