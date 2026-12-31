import { Worker } from "glide-mq";
new Worker("mail", async job => {
  switch (job.name) {
    case "send":
    case "cleanup":
    case "moved":
    case "wait":
    case "timer":
    case "flow":
    case "nested":
    case "actual":
    case "other":
    case "fallback":
    case "routed":
    case "older":
    case "newer":
      return job.data;
  }
});
