import { SEND } from "./names";

export default async function process(job) {
  const input = job.data;
  if (job.name === SEND) return handle(job.data);
  else return save(input);
}
