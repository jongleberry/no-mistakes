import { Queue } from "bullmq";

export class Producers {
  private foreignProcessor = new Queue("foreign-processor");
  private foreignWorker = new Queue("foreign-worker");
  private dispatched = new Queue("dispatched");
  private repeated = new Queue("repeated");
  private injected = new Queue("injected");

  send() {
    this.foreignProcessor.add("foreign-job", {});
    this.foreignWorker.add("thread-job", {});
    this.dispatched.add("handled", {});
    this.dispatched.add("missed", {});
    this.repeated.add("again", {});
    this.injected.add("sent", {});
  }
}
