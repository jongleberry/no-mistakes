import { ordersQueue } from "./orders";

export const refund = (id: string) => ordersQueue.add("refund", { id };
