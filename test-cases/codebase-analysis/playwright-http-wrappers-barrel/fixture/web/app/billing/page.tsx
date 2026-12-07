import { billingApi } from "../../http";

export default async function BillingPage() {
  await billingApi.list();
  return <main>Billing</main>;
}
