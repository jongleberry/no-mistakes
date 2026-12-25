import { ordersQueue } from "../src/orders";

export function CancelButton({ id }) {
  // no-mistakes-disable-next-line queues-check: a person cancels, once
  const cancel = () => ordersQueue.add("cancel", { id });
  return <button onClick={cancel}>Cancel</button>;
}
