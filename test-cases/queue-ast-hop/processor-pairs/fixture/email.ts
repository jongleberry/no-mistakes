export default async (job) => {
  if (job.name === "send-email") return send(job.data);
};
