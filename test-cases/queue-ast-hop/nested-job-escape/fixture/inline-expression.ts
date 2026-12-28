import { Worker } from "bullmq";

new Worker("q", async (job) => {
  switch (job.name) {
    case "a": {
      await withTx(function () {
        return save(job);
      });
    }
  }
});
