import { auditsQueue } from "./audits-queues";
import { pushesQueue } from "./pushes-queues";
import { emailsQueue, smsQueue } from "./queues";
import { reportsQueue } from "./reports-queues";

export function signup(userId: string) {
  emailsQueue.add("sendWelcome", { userId });
  smsQueue.add("sendCode", { userId });
  reportsQueue.add("build", { userId });
  auditsQueue.add("build", { userId });
  pushesQueue.add("deliverAndroid", { userId });
  pushesQueue.add("deliverIos", { userId });
}
