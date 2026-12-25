import { Processor, Processor as Consumer, WorkerHost } from "@nestjs/bullmq";
import * as nest from "@nestjs/bullmq";

@Processor("string-name")
export class StringName extends WorkerHost {
  async process(job: { name: string }) {
    switch (job.name) {
      case "string-job":
        return job.name;
    }
  }
}

@Processor({ name: "object-name" })
export class ObjectName extends WorkerHost {
  async process() {
    return true;
  }
}

@nest.Processor("namespace-import", { concurrency: 2 })
export class NamespaceImport extends nest.WorkerHost {}

@Consumer("renamed")
export class Renamed extends WorkerHost {
  async process() {
    return true;
  }
}

@Processor("handed-on")
export class HandedOn extends WorkerHost {
  async process(job: { name: string }) {
    if (job.name === "known-job") return true;
    return this.handle(job);
  }

  private handle(job: { name: string }) {
    return job;
  }
}
