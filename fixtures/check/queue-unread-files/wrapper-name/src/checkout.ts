import { makeEnqueue } from "@shop/jobs";
import { ORDERS } from "./queue-names";

const place = makeEnqueue(ORDERS, "place");

export const checkout = (id: string) => place({ id }, { priority: 1 });
