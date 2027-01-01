import * as mq from "glide-mq";
new mq.Worker("alpha", async (job) => {
  if (job.name === "flow-child") return job.data;
});
