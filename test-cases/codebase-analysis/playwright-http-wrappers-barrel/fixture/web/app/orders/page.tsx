import { ordersApi } from "../../http";

export default async function OrdersPage() {
  await ordersApi.list();
  return <main>Orders</main>;
}
