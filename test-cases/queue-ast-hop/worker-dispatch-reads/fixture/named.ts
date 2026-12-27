import { Worker } from "bullmq";

function process(task) {
  run({ job: task });
}
new Worker("q", process);
