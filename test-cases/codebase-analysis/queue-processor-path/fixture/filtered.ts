export { process } from "./factory";
export default function audit(job) {
  if (job.name === "bleach") return job.data;
}
