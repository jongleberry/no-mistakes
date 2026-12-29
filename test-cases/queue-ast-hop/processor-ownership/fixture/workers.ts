import { Worker } from "bullmq";
import path from "node:path";
import { route, stable } from "./routes";
import swapped from "./swapped";

export function start(config) {
  new Worker("config", async (job) => {
    if (config.name === "prod") log();
    await send(job.data);
  });
}
export const mount = (deps) => {
  new Worker("deps", async (job) => send(deps, job.data));
};
function enable(options) {
  new Worker("filter", async (task) => {
    if (options.name === "prod") return;
    if (task.name === "sync") return send(task.data);
  });
}
export { enable };
new Worker("overridden", path.join(__dirname, "overridden.js"));
new Worker("replaced", route);
new Worker("swapped", swapped);
new Worker("stable", stable);
new Worker("plain", path.join(__dirname, "plain.js"));
