producer.produce(JSON.generate(payload), topic: "ruby.computed_payload")
producer.produce(
  { topic: "ghost.nested" },
  topic: "ruby.multiline"
)
producer.produce({ topic: "ruby.hash" })
producer.produce(payload, headers: { topic: "ghost.headers" })
example = 'producer.produce(payload, topic: "ghost.example")'
example = 'consumer.subscribe("ghost.subscribe")'
consumer.subscribe('mail.#{tenant}')
consumer.subscribe("mail.#{tenant}")
producer.produce(payload, topic: "ghost.#$tenant")
producer.produce(payload, topic: "ghost.#@tenant")
example = 'producer.send("ghost.shared.send")'
example = 'consumer.subscribe({ topic: "ghost.shared.named" })'
example = 'consumer.subscribe(["ghost.shared.array"])'
