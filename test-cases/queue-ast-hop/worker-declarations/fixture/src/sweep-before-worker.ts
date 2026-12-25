// A single-flight sweep in a processor that is declared before its worker.
import { Queue, Worker } from "bullmq";
import { sweep } from "@fixture/maintenance";

const maintenance = new Queue("maintenance");
maintenance.add("daily", {});

const run = async (job: { name: string }) => {
  switch (job.name) {
    case "daily":
      return sweep();
  }
};

new Worker("maintenance", run);
