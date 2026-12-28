import { emailsQueue, smsQueue } from "./queues";

emailsQueue.add("sendWelcome", {});
smsQueue.add("sendCode", {});
