import { Processor, WorkerHost } from "@nestjs/bullmq";
import { Queue, RateLimitError, Worker } from "bullmq";

export class MailProducers {
  private mail = new Queue("mail");
  private push = new Queue("push");

  send() {
    this.mail.add("welcome", {});
    this.mail.add("digest", {});
    this.push.add("alert", {});
    this.push.add("reminder", {});
  }
}

@Processor("mail")
export class MailProcessor extends WorkerHost {
  async process(job: { name: string }) {
    switch (job.name) {
      case "welcome":
        throw new RateLimitError();
      case "digest":
        return true;
    }
  }
}

@Processor({ name: "push" })
export class PushProcessor extends WorkerHost {
  async process(job: { name: string }) {
    if (job.name === "alert") return true;
    if (job.name === "reminder") throw Worker.RateLimitError();
  }
}
