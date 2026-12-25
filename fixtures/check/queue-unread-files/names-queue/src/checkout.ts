import { makeInvoiceEnqueue, makeOrderEnqueue } from "@shop/jobs";

const bill = makeInvoiceEnqueue("bill");
const place = makeOrderEnqueue("place");

export async function checkout(id: string) {
  await bill({ id }, { priority: 1 });
  await place({ id }, { priority: 1 });
}
