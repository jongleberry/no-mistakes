import { Worker } from "bullmq";

const process = async (job) => {
  switch (job.name) {
    case "a": {
      await withTx(() => save(job));
    }
  }
};
new Worker("q", process);
