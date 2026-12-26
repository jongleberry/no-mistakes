import { Queue } from "bullmq";
import shared from "./shared";

declare const passedOptions: Record<string, unknown>;

const local = new Queue(process.env.QUEUE_NAME!);
const complete = new Queue(process.env.QUEUE_NAME!, { defaultJobOptions: { attempts: 3 } });
const open = new Queue(process.env.QUEUE_NAME!, { defaultJobOptions: passedOptions });

export async function send(id: string) {
  await local.add("missing", { id });
  await shared.add("missing", { id });

  await local.add("open-options", { id }, passedOptions);
  await open.add("open-defaults", { id });

  await local.add("sets-the-option", { id }, { attempts: 3 });
  await local.add("sets-the-option", { id }, { ...passedOptions, attempts: 3 });
  await complete.add("queue-sets-the-option", { id });
  await complete.add("queue-sets-the-option", { id }, passedOptions);
}

export function collect(tags: { add(name: string, data: object): void }) {
  tags.add("not-a-queue", {});
}
