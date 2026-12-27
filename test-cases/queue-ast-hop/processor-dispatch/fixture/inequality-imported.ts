declare function handle(job: { name: string }): unknown;
export default function process(job: { name: string }) {
  if (job.name !== 'imported-literal-skip') return handle(job);
}
