import { enqueueJob, sendJob } from "@shop/jobs";
import { ordersQueue } from "../src/orders";

export function RetryButton({ id }) {
  const retry = () => enqueueJob(ordersQueue, "retry", { id });
  const notify = () => sendJob(ordersQueue, "notify", { id });
  return <button onClick={() => retry().then(notify)}>Retry</button>;
}
