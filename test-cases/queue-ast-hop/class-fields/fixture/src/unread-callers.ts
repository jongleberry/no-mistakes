// The static field is reachable outside the class. Parameters, getters and
// inherited fields remain unproven. See unread-workers.ts.
import { FlowProducer, Queue } from "bullmq";

export class BaseHolder {
  protected queue = new Queue("unread-inherited");
}

export class Inherited extends BaseHolder {
  send() {
    return this.queue.add("inherited-job", {});
  }
}

export class PublicHolder {
  queue = new Queue("unread-public");
}

export function sendThroughPublic(holder: PublicHolder) {
  return holder.queue.add("public-job", {});
}

export class GetterHolder {
  private queue = new Queue("unread-getter");

  get jobs() {
    return this.queue;
  }
}

export function sendThroughGetter(holder: GetterHolder) {
  return holder.jobs.add("getter-job", {});
}

export class StaticHolder {
  static queue = new Queue("unread-static");
}

export function sendThroughStatic() {
  return StaticHolder.queue.add("static-job", {});
}

export class FlowHolder {
  private readonly flow = new FlowProducer();

  send() {
    return this.flow.add({ name: "flow-parent", queueName: "unread-flow", data: {} });
  }
}

// Controls: a variable declares these queues, so their workers are judged.
export const constOnly = new Queue("control-const");
export const constAndField = new Queue("control-both");

export class AlsoHolder {
  queue = new Queue("control-both");
}
