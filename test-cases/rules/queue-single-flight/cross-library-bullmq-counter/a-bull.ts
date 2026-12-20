import { Queue as BullQueue } from "bullmq";

export const bullQueue = new BullQueue("maintenance");
