import { Worker } from "bullmq";

new Worker("q", async (job) => {
  switch (job.name) {
    case "a": {
      function persist() {
        return save(job);
      }
      await withTx(persist);
    }
  }
});
