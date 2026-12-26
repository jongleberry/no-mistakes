import { Queue } from "bullmq";
import { shared } from "./queues";

const local = new Queue(process.env.QUEUE_NAME!);
const complete = new Queue(process.env.QUEUE_NAME!, { defaultJobOptions: { attempts: 3 } });

export async function send(queueName: string, id: string) {
  const passed = new Queue(queueName);
  await local.add("not-judged", { id });
  await passed.add("not-judged", { id });
  await shared.add("not-judged", { id });

  await local.add("sets-the-option", { id }, { attempts: 3 });
  await complete.add("queue-sets-the-option", { id });
}

export function collect(tags: { add(name: string, data: object): void }) {
  tags.add("not-a-queue", {});
}
