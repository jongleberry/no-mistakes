producer.produce(JSON.generate(payload), topic: "ruby.computed_payload")
producer.produce(
  { topic: "ghost.nested" },
  topic: "ruby.multiline"
)
producer.produce({ topic: "ruby.hash" })
producer.produce({ :topic => "ruby.symbol_hash" })
producer.produce(payload, **{ topic: "ruby.keyword_splat" })
options = { topic: "ghost.computed_splat" }
producer.produce(payload, **options)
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
producer.produce({ topic: "ruby.forwarded" }, &callback)
topic = :payload
producer.produce({ topic => "ghost.dynamic_key" })
example = %q{producer.send("ghost.percent")}
example = <<~EXAMPLE
  producer.send("ghost.heredoc")
EXAMPLE
# producer.send("ghost.comment")
result = "#{producer.send('ruby.interpolation')}"
producer.send("#{producer.send("ruby.nested_interpolation")}")
result = "#{'producer.send("ghost.interpolated_example")'}"
example = 'consumer.subscribe({'; consumer.subscribe({ topic: "ruby.after_example" })
example = :'producer.send("ghost.symbol")'
example = %i[producer.send("ghost.symbol_array")]
result = :"#{producer.send('ruby.symbol_interpolation')}"
