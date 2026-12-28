export default async function process(job) {
  switch (job.name) {
    case "a": {
      function persist() {
        return save(job);
      }
      await withTx(persist);
    }
  }
}
