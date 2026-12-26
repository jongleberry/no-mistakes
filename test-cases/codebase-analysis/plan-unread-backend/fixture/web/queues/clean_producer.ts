export async function sendPaid(producer: { send: (input: { topic: string }) => Promise<void> }) {
  await producer.send({ topic: 'orders.paid' });
}
