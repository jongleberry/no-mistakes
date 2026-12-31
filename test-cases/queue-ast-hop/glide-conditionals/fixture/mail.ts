import { Worker } from "glide-mq";
new Worker("mail", async job => {
  switch (job.name) {
    case "send":
    case "child":
    case "logical":
    case "timer":
    case "shadow":
    case "imported":
    case "old":
    case "new":
    case "route":
    case "parent":
    case "first":
    case "second":
    case "early":
    case "late":
      return job.data;
  }
});
