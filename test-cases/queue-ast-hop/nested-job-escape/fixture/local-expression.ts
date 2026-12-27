import { Worker } from "bullmq";

const process = async (job) => {
  switch (job.name) {
    case "a": {
      await withTx(function () {
        return save(job);
      });
    }
  }
};
new Worker("q", process);
