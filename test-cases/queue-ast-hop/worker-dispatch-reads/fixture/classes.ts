import { Processor } from "@nestjs/bullmq";

@Processor("q")
class Jobs {
  process(job) {
    const { name } = job;
    return handlers[name]();
  }
}
