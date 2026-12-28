import { SEND } from "./names";

export default async function process(job) {
  if (job.name === SEND) return handle(job.data);
  console.log(job.name);
}
