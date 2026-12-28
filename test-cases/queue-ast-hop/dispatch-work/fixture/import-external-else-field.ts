import { SEND } from "./names";

export default async function process(job) {
  const { id } = job.data;
  if (job.name === SEND) return handle(job.data);
  else return save(id);
}
