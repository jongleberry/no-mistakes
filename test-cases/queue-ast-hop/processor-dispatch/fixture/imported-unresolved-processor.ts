import { IMPORTED_ALPHA, MISSING_JOB } from './job-names.js';
export default function process(job: { name: string }) {
  if (job.name === IMPORTED_ALPHA) return;
  if (job.name === MISSING_JOB) return;
}
