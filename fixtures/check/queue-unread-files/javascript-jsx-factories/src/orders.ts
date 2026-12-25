import { Queue } from "bullmq";

export const ordersQueue = new Queue("orders");

export const placeOrder = (id: string) => ordersQueue.add("place", { id });
