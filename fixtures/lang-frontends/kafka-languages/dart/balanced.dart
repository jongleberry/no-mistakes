void publish() {
  producer.produce(
    makePayload(nested()),
    topic: "dart.multiline",
  );
  producer.produce({topic: "dart.map"});
  producer.produce(payload: {topic: "ghost.nested"});
  final example = 'producer.produce(topic: "ghost.example")';
}
