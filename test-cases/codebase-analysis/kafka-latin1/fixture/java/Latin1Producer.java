package shop;

// Café orders.
class Latin1Producer {
  void send(Producer producer) {
    producer.send(new ProducerRecord<>("orders.created", null, "ok"));
  }
}
