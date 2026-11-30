void publish(dynamic producer) {
  producer.produce(topic: 'dart.control');
  producer.produce(topic: 'bad.\u{110000}');
  producer.produce(topic: 'bad.\uD800');
  producer.produce(topic: 'bad.\xzz');
  producer.produce(topic: 'bad.\u{qq}');
  producer.produce(topic: 'bad.\uqqqq');
  producer.produce(topic: );
}
