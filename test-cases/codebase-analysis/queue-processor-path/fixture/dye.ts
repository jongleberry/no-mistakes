import { Worker } from "bullmq";
new Worker("linen", `${__dirname}/vat.js`);
new Worker("linen", `${__dirname}/missing.js`);
new Worker("linen", `${__dirname}/dispatch.js`);
new Worker("linen", `${__dirname}/fold.js`);
export function install(__dirname: string) {
  return new Worker("linen", `${__dirname}/wrong.js`);
}
import path from "node:path";
import { makeProcessor } from "./factory";
import { process } from "./barrel";
new Worker("linen", path.join(__dirname, "join.js"));
const finish = `${__dirname}/finish.js`;
new Worker("linen", finish);
new Worker("linen", makeProcessor());
new Worker("linen", `${__dirname}/mixed.js`);
new Worker("linen", process);
import { process as other } from "./filtered";
new Worker("linen", other);
function local(job) {
  return job.data;
}
new Worker("linen", local);
const inline = (job) => job.id;
new Worker("linen", inline);
new Worker("linen", path.join(__dirname, dynamicFile));
import * as processors from "./namespace";
new Worker("linen", processors.default);
import * as shadowed from "./wrong";
export function start(shadowed) {
  return new Worker("linen", shadowed.default);
}
new Worker(dynamicQueue, `${__dirname}/absent.js`);
new Worker("linen", `${__dirname}/forward.js`);
