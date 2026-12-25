import { makeEnqueue } from "@shop/jobs";

const place = makeEnqueue("orders", "place");
const keep = makeEnqueue("orders", "keep");

export const placeOrder = (id: string) => place({ id }, { priority: 1 });
export const keepOrder = (id: string) =>
  keep({ id }, { attempts: 2, priority: 1, removeOnComplete: false });
