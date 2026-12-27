import { BASE } from './names';
export default async function process(job) {
  if (strict) {
    if (job.name !== BASE) return;
  }
  await handle(job);
}
