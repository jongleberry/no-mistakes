import { Queue } from "bullmq";
const mail = new Queue("mail");
export const send = () => mail.add("welcome", {});
