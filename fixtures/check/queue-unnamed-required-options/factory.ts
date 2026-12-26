import { createQueue } from "./create-queue";

const plain = createQueue(process.env.QUEUE_NAME!);
const complete = createQueue(process.env.QUEUE_NAME!, { defaultJobOptions: { attempts: 3 } });

export async function send(id: string) {
  await plain.add("missing", { id });
  await complete.add("queue-sets-the-option", { id });
}
