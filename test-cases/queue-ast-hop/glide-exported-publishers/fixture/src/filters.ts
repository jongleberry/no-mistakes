import { Broadcast, BroadcastWorker } from "glide-mq";

const subject = "orders";
const events = new Broadcast("news");
events.publish("orders", {});

export function start(subject: string) {
  new BroadcastWorker("news", async () => {}, { subjects: [subject] });
}
