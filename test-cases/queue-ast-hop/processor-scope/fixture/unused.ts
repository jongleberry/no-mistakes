export default async (job) => {
  function unused() { return job.name === "import"; }
  if (job.name === "sync") return 1;
};
