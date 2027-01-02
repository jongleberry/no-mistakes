import { Queue } from "bullmq";
export const mail = new Queue("mail");
export function open() { return { mail }; }
