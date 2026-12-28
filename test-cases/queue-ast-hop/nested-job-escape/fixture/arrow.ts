export default async function process(job) {
  switch (job.name) {
    case "a": {
      await withTx(() => save(job));
    }
  }
}
