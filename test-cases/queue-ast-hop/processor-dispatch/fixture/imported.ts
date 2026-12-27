import { IMPORTED_ALPHA as RENAMED_ALPHA, IMPORTED_BETA, IMPORTED_GAMMA } from './job-name-barrel.js';
export default function process(job: { name: string }) {
  if (job.name === RENAMED_ALPHA) return;
  if (job.name === IMPORTED_GAMMA) return;
  switch (job.name) { case IMPORTED_BETA: return; }
}
