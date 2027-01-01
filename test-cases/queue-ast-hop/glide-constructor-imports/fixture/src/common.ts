const { Broadcast, BroadcastWorker } = require("./barrel");
new Broadcast("common").publish("called", {});
new BroadcastWorker("common", async job => {
  if (job.name === "called") return job.data;
});
