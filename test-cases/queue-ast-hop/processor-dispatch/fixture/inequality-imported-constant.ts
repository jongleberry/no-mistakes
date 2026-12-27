import { IMPORTED_SKIP } from './job-names.js';
declare function handle(job: { name: string }): unknown;
export default function process(job: { name: string }) {
  if (job.name !== IMPORTED_SKIP) return handle(job);
}
