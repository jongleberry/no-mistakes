import { EMAIL, TEXT } from "./names";
export default async (job) => {
  if (job.name === TEXT) return send(job.data);
};
