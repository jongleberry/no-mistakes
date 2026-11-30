void publish() {
  producer.produce(topic: 'ord\x65rs');
  producer.produce({'t\u006fpic': "shipp\u{65}d"});
  producer.produce(topic: r'raw.\x65');
  producer.produce(topic: 'ghost.\u{110000}');
  producer.produce(topic: 'ghost.$tenant\x65');
  producer.produce(topic: "\$orders");
  producer.produce(topic: "quoted.\"");
  producer.produce(topic: "ghost.\r");
  producer.produce(topic: """triple""");
  producer.produce(topic: """ghost.$tenant""");
  producer.produce({'topic': 'ghost.spread', ...overrides});
  producer.produce({...overrides, 'topic': 'map.last', 'headers': headers});
  producer.produce({'topic': 'ghost.computed', key: value});
  producer.produce({'topic': 'ghost.duplicate', 'topic': configuredTopic});
  consumer.subscribe({topic: "orders"});
}
