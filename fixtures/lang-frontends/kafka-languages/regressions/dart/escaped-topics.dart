void publish() {
  producer.produce(topic: 'ord\x65rs');
  producer.produce({'t\u006fpic': "shipp\u{65}d"});
  producer.produce(topic: r'raw.\x65');
  producer.produce(topic: 'ghost.\u{110000}');
  producer.produce(topic: 'ghost.$tenant\x65');
  producer.produce(topic: "ghost.$\{tenant}");
  producer.produce(topic: "\$orders");
  producer.produce(topic: "quoted.\"");
  producer.produce(topic: "ghost.\r");
  producer.produce(topic: 'ghost.\uD800');
  producer.produce(topic: 'ghost.\q');
  producer.produce(topic: """triple""");
  producer.produce(topic: """ghost.$tenant""");
  producer.produce({'topic': 'ghost.spread', ...overrides});
  producer.produce({...overrides, 'topic': 'map.last', 'headers': headers});
  producer.produce({'topic': 'ghost.computed', key: value});
  producer.produce({'topic': 'ghost.duplicate', 'topic': configuredTopic});
  producer.produce({'topic': 'map.empty_key', '': true, r"": false});
  producer.produce(topic: '');
  producer.produce(topic: "hash.#{tenant}");
  producer.produce(topic: r"hash.raw.#{tenant}");
  producer.produce(topic: """hash.triple.#{tenant}""");
  producer.produce({'topic': 'map.typed_keys', 0: false, true: false, null: false, 1.5: false});
  producer.produce(topic: """ghost.
multiline""");
  producer.produce(topic: r"""ghost.
multiline""");
  consumer.subscribe({"topic": "ord\x65rs"});
  consumer.subscribe(['ord\u0065rs']);
  consumer.subscribe({"topic": "ghost.\uD800"});
}
