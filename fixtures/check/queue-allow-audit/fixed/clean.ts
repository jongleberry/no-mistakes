import { Queue, Worker } from "bullmq";

const mail = new Queue("mail");
new Worker("mail", async () => {});
await mail.add("send", {}, { removeOnComplete: true, removeOnFail: 100 });

const seen = new Set<string>();
seen.add("send");
