package shop;

// Cafe orders.
class Utf8Consumer {
  void listen(Consumer consumer) {
    consumer.subscribe(List.of("orders.created"));
  }
}
