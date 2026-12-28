import { SEND } from "./names";

export default async function process(job) {
  if (job.name === SEND) return handle(job.data);
  else return save(job.data);
}
