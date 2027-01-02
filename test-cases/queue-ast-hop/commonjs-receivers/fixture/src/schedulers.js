const { Queue } = require("bullmq");
const mail = new Queue("mail");
mail.upsertJobScheduler("local", { every: 1000 }, { name: "local", data: {} });
class Service {
  queue = new Queue("mail");
  schedule() {
    this.queue.upsertJobScheduler("field", { every: 1000 }, { name: "field", data: {} });
  }
}
