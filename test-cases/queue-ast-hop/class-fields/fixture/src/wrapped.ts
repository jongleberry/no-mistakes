import { Queue } from "bullmq";
import { makeReturnedEnqueue } from "./helpers";

export class Wrapped {
  private readonly queue = new Queue("wrapped");

  async report() {
    const send = makeReturnedEnqueue(this.queue, "one");
    await send({}, { jobId: "e:f", removeOnComplete: false, removeOnFail: true });
  }

  async quiet() {
    const send = makeReturnedEnqueue(this.queue, "two");
    await send({}, { jobId: "e-f", removeOnComplete: true, removeOnFail: true });
  }
}
