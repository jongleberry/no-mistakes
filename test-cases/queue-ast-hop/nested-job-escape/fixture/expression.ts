export default async function process(job) {
  switch (job.name) {
    case "a": {
      await withTx(function () {
        return save(job);
      });
    }
  }
}
