import { createQueue } from "./create-queue";

const orders = createQueue(process.env.QUEUE_NAME!);

export async function retryOrder(id: string) {
  const job = await orders.getJob(id);
  if ((await job?.getState()) === "failed") await job?.retry();
}
