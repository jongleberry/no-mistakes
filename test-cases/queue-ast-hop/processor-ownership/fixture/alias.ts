import { Worker } from "bullmq";
function launch({ name: stage }) {
  new Worker("alias", async (job) => {
    if (stage === "prod") log();
    return send(job.data);
  });
}
export default launch;
