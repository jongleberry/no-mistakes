export default async (job) => {
  if (job.name === "send-text") return send(job.data);
};
