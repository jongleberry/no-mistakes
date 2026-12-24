package shop;

// Café orders.
class Latin1Consumer {
  void listen(Consumer consumer) {
    consumer.subscribe(List.of("orders.created"));
  }
}
