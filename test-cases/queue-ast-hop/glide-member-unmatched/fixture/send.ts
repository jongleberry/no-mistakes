import { Queue } from "glide-mq";
class Jobs {
  static q = new Queue("mail", {});
  static go() { return Jobs.q.add("send", {}); }
}
