import { emailsQueue } from "./queues";

export class Signup {
  welcome(userId: string) {
    return emailsQueue.add("sendWelcome", { userId });
  }
}
