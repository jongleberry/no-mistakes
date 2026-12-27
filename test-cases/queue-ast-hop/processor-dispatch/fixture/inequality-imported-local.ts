const LOCAL_SKIP = 'imported-local-skip';
declare function handle(job: { name: string }): unknown;
export default function process(job: { name: string }) {
  if (job.name !== LOCAL_SKIP) return handle(job);
}
