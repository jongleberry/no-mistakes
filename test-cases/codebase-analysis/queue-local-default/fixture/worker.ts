import { Worker } from "bullmq";
import processor from "./processor";
import { process } from "./barrel";
new Worker("linen", processor);
new Worker("linen", process);
function start() {
  new Worker("linen", late);
}
const late = `${__dirname}/late.js`;
start();
new Worker("wool", `${__dirname}/filter.js`);
import { sort } from "./alias";
new Worker("linen", sort);
