import { EMAIL, TEXT } from "./names";
export default async (job) => {
  if (job.name !== EMAIL) return;
  return send(job.data);
};
