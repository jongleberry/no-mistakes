export default async function printReceipt(job) {
  if (job.name === "print") return job.data.id;
  return [job.name;
}
