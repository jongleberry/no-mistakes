void publish() {
  producer.produce(
    makePayload(nested()),
    topic: "dart.multiline",
  );
  const topic = 'payload';
  producer.produce({'topic': "dart.map", topic: 'ghost.dynamic_key'});
  producer.produce({'topic': 'dart.quoted_key'});
  producer..produce(topic: "dart.cascade");
  producer.produce(payload: {topic: "ghost.nested"});
  final example = 'producer.produce(topic: "ghost.example")';
}
