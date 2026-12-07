import { getOrder } from "../../http/orders";

export default async function OrdersPage() {
  await getOrder("123");
  return <main>Orders</main>;
}
