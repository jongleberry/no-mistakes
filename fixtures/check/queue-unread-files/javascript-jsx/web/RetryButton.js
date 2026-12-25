import { ordersQueue } from "../src/orders";

export function RetryButton({ id }) {
  return <button onClick={() => ordersQueue.add("retry", { id })}>Retry</button>;
}
