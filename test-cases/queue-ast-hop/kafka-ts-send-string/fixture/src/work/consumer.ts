export function listen(
  consumer: { subscribe: (input: { topic: string }) => void },
) {
  consumer.subscribe({ topic: "order.nest" });
  consumer.subscribe({ topic: "order.injected" });
  consumer.subscribe({ topic: "order.kafkajs" });
  consumer.subscribe({ topic: "order.mixed" });
}
