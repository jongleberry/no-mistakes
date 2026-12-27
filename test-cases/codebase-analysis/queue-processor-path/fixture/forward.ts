import { process as dispatch } from "./factory";
export default function forward(job) {
  if (job.name === "bleach") return job.data;
  return dispatch(job);
}
