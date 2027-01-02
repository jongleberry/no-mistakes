import { Broadcast, Queue, FlowProducer } from "glide-mq";

export default class Jobs {
  static bus = new Broadcast("orders", {});
  static flow = new FlowProducer({});
  q = new Queue("outbox", {});
  unknown = new Queue(process.env.QUEUE, {});
}
export const jobs = new Jobs();
export const queues = { audit: new Queue("audit", {}) };
export class Other { static q = new Set(); }
