import { Broadcast as Stream, BroadcastWorker as Subscriber, Worker } from "./barrel";
const stream = new Stream("orders");
stream.publish("sent", {});
new Subscriber("orders", async job => {
  if (job.name === "sent") return job.data;
});
new Worker("orders", async job => {
  if (job.name === "sent") return job.data;
});
