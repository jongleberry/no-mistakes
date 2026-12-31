export async function sendOrder(
  producer: { send: (input: { topic: string; messages: unknown[] }) => Promise<void> },
) {
  await producer.send({ topic: "order.kafkajs", messages: [] });
}
