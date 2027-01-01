import { Queue, Worker, Broadcast, BroadcastWorker } from "glide-mq";

export function send() {
  { const name = "wrong"; const job = "wrong"; void [name, job]; }
  const queue = new Queue(name, {});
  queue.add(job, {});
  queue.addBulk([{ name: job, data: {} }]);
  const b = new Broadcast(name, {});
  b.publish(job, {});
  new Worker(name, async () => {});
  new BroadcastWorker(name, async () => {}, { subjects: [job] });
}
const name = "mail";
const job = "delivered";

export function unknown(name: string, job: string) {
  new Worker(name, async () => {});
  const queue = new Queue(name, {});
  queue.add(job, {});
  const b = new Broadcast(name, {});
  b.publish(job, {});
}
