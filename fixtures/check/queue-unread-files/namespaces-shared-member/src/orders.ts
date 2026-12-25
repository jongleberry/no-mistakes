import { Queue } from "bullmq";

const ordersQueue = new Queue("orders");

export const placeOrder = (id: string) => ordersQueue.add("place", { id });
