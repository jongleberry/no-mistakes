import { SEND } from "./names";

export default async function process(job) {
  const saved = await save(job.data);
  if (job.name === SEND) return;
}
