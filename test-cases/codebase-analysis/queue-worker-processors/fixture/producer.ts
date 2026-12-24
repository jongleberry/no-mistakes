import { auditsQueue, emailsQueue, pushesQueue, reportsQueue, smsQueue } from "./queues";

export function signup(userId: string) {
  emailsQueue.add("sendWelcome", { userId });
  emailsQueue.add("cleanup", { userId });
  smsQueue.add("sendCode", { userId });
  reportsQueue.add("build", { userId });
  auditsQueue.add("build", { userId });
  pushesQueue.add("deliverAndroid", { userId });
  pushesQueue.add("deliverIos", { userId });
}
