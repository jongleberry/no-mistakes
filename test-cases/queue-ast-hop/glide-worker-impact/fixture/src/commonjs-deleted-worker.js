const { Worker } = require("glide-mq");
new Worker("alpha", async (job) => {
  if (job.name === "commonjs-deleted") return job.data;
});
