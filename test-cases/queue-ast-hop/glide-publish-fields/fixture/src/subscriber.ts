import * as glide from "glide-mq";

new glide.BroadcastWorker("events", async (job) => {
  switch (job.name) {
    case "instance":
    case "typed":
    case "static":
      return job.data;
  }
});
