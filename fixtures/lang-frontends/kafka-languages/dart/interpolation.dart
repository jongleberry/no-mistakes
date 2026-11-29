void publish() {
  producer.produce(topic: 'mail.$tenant', messages: const []);
  producer.produce(topic: 'mail.${tenant}', messages: const []);
  producer.produce(topic: 'mail.\$1', messages: const []);
}
