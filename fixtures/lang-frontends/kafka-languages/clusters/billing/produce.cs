using Confluent.Kafka;

class BillingProducer
{
    Task Publish(IProducer<string, string> producer, Message<string, string> message) =>
        producer.ProduceAsync("mail.welcome", message);
}
