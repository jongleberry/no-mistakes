import { Worker } from "bullmq";

const process = async (job) => {
  switch (job.name) {
    case "a": {
      function persist() {
        return save(job);
      }
      await withTx(persist);
    }
  }
};
new Worker("q", process);
