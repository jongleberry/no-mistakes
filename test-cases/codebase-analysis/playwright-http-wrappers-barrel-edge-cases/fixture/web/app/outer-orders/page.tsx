import { ordersApi } from "../../http/outer";

export default async function OuterOrdersPage() {
  await ordersApi.list();
  return <main>Outer Orders</main>;
}
