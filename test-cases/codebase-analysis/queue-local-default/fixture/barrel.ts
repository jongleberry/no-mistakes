const audit = (job) => {
  if (job.name === "bleach") return job.data;
};
export default audit;
export { process } from "./factory";
