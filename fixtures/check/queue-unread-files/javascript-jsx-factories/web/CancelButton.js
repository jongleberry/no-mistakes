import { enqueueJob, sendJob } from "@shop/jobs";
import { ordersQueue } from "../src/orders";

export function CancelButton({ id }) {
  const cancel = () => enqueueJob(ordersQueue, "cancel", { id }, { attempts: 3 });
  const refund = () => sendJob(ordersQueue, "refund", { id }, { attempts: 3 });
  return <button onClick={() => cancel().then(refund)}>Cancel</button>;
}
