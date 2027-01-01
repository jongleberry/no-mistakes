import { Queue, Worker } from "glide-mq";
import { spec, other } from "./names";

const queue = new Queue("orders");
const mutable = { name: "send" };
mutable.name = "pack";
enum Edited { PACK = "send" }
Edited.PACK = "pack";
new Worker("orders", async job => {
  switch (job.name) {
    case spec.name:
      await queue.add("pack", {}, { jobId: job.id });
      break;
    case other.name:
      await queue.add("pack", {}, { jobId: job.id });
  }
  switch (job.name) {
    case mutable.name:
      await queue.add("pack", {}, { jobId: job.id });
  }
  switch (job.name) {
    case Edited.PACK:
      await queue.add("pack", {}, { jobId: job.id });
  }
  if ("send" === job.name) {
    switch (job.name) { default: await queue.add("pack", {}, { jobId: job.id }); }
  }
});
