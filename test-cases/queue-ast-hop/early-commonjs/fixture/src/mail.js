const { Queue } = require("bullmq");
function schedule() {
  return mail.upsertJobScheduler("daily", { every: 1000 }, { name: "send" });
}
function enqueue() {
  mail.add("send", {});
  mail.add("ready", {}, { attempts: 3 });
}
const mail = new Queue("mail");
