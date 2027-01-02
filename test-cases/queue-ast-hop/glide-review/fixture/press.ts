import { Worker } from "glide-mq";
new Worker("press", async job => {
  switch (job.name) {
    case "initial":
    case "computed":
    case "assigned":
    case "aliased":
    case "nestedMutation":
    case "deleted":
    case "reassigned":
    case "shared":
    case "changed":
      return job.data;
  }
});
