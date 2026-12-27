export function withLogging(process) {
  return async (job) => {
    console.log(job.id);
    return process(job);
  };
}
