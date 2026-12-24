import { ordersQueue } from "../../src/orders";

export async function retryFromDashboard(id: string) {
  const job = await ordersQueue.getJob(id);
  if ((await job?.getState()) === "failed") {
    await job?.retry();
  }
}
