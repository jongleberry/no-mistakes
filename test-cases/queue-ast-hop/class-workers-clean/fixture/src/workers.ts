import { Worker } from "bullmq";
import * as bull from "bullmq";

new Worker("plain", async (job) => job.data);

export class Extended extends Worker {
  constructor() {
    super("extended", async (job) => {
      if (job.name === "extended-job") return job.data;
    });
  }
}

export class Namespaced extends bull.Worker {
  constructor() {
    super("namespaced", async (job) => job.data);
  }
}
