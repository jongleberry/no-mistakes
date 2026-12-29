export default async (job) => {
  return (() => { if (job.name === "sync") return 1; })();
};
