void publish() {
  producer.produce(topic: 'ord\x65rs');
  producer.produce({'t\u006fpic': "shipp\u{65}d"});
  producer.produce(topic: r'raw.\x65');
  producer.produce(topic: 'ghost.\u{110000}');
  producer.produce(topic: 'ghost.$tenant\x65');
  producer.produce(topic: "\$orders");
  producer.produce(topic: "quoted.\"");
  producer.produce(topic: "ghost.\r");
  consumer.subscribe({topic: "orders"});
}
