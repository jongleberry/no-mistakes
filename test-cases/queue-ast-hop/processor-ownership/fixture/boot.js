import { Worker } from "bullmq";
module.exports = function boot(config) {
  new Worker("boot", function (job) {
    if (config.name === "prod") log();
    return send(job.data);
  });
};
