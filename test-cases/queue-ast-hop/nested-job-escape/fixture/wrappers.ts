import { Worker } from "bullmq";

function replace(callback) {
  return other;
}
function changed(callback) {
  return callback;
}
changed = replace;

new Worker("q", replace((job) => job.name === "a"));
new Worker("q", changed((job) => job.name === "a"));
