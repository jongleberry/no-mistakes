export async function sendRefunded(producer: { send: (input: { topic: string }) => Promise<void> }) {
  await producer.send({ topic: 'orders.refunded' });
}
