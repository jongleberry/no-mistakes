import { replacement } from "./replacement";
export default function process(job) {
  if (job.name === "sync") return 1;
}
process = replacement;
