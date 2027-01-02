export function listen(
  consumer: { subscribe: (input: { topic: string }) => void },
) {
  consumer.subscribe({ topic: "order.nest" });
  consumer.subscribe({ topic: "order.injected" });
  consumer.subscribe({ topic: "order.kafkajs" });
  consumer.subscribe({ topic: "order.mixed" });
  consumer.subscribe({ topic: "order.inherited" });
  consumer.subscribe({ topic: "order.on_init" });
  consumer.subscribe({ topic: "order.as_proxy" });
  consumer.subscribe({ topic: "order.satisfies" });
}
