import { replacement } from "./replacement";
export function route(job) {
  if (job.name === "sync") return 1;
}
route = replacement;
export function stable(task) {
  if (task.name === "sync") return 1;
}
