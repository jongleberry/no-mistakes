export { run as via, default as via2 } from "./real";
export function unrelated(job) {
  if (job.name === "a") return special(job.data);
}
export { opaque } from "./missing";
