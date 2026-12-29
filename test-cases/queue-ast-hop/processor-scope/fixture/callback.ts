export async function scan(job) {
  switch (job.name) {
    case "sync":
      return (await pool.getJobs()).some((job) => job.name === "import");
  }
}
