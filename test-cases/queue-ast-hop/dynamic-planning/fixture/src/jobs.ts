import { Queue } from "bullmq";
export const mail = new Queue("mail");
export const alerts = new Queue("alerts");
