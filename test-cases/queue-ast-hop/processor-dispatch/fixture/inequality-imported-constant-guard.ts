import { IMPORTED_GUARD_JOB } from './job-names.js';
export default function process(job: { name: string }) {
  if (job.name !== IMPORTED_GUARD_JOB) return;
}
