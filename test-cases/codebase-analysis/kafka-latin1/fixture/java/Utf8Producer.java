package shop;

// Cafe orders.
class Utf8Producer {
  void send(Producer producer) {
    producer.send(new ProducerRecord<>("orders.created", null, "ok"));
  }
}
