void publish() {
  producer.produce(
    makePayload(nested()),
    topic: "dart.multiline",
  );
  const topic = 'payload';
  producer.produce({'topic': "dart.map", topic: 'ghost.dynamic_key'}, flush: true);
  producer.produce({'topic': 'ghost.earlier_positional'}, payload, flush: true);
  producer.produce({'topic': 'dart.quoted_key'});
  producer.produce(topic: r'dart.raw.$tenant');
  producer.produce({r'topic': r"dart.raw_map"});
  producer.produce(topic: r'ghost.concatenated.' '${tenant}');
  producer..produce(topic: "dart.cascade");
  producer..configure().produce(topic: "dart.chained_cascade");
  producer.produce(payload: {topic: "ghost.nested"});
  final example = 'producer.produce(topic: "ghost.example")';
}
