const LOCAL_GUARD_JOB = 'imported-local-guard-job';
export default function process(job: { name: string }) {
  if (job.name !== LOCAL_GUARD_JOB) return;
}
