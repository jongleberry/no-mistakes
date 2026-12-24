import { Queue } from "bullmq";

const importsQueue = new Queue("imports");

export async function backfillImports(id: string) {
  await importsQueue.add("load", { id });
}
