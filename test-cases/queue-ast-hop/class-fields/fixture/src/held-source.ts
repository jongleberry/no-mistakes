import { Queue } from "bullmq";
import { OrderRepository } from "./repository";

export const heldRepository = new OrderRepository();
export const heldQueue = new Queue("held-queue");
