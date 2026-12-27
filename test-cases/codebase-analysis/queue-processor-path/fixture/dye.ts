import { Worker } from "bullmq";
new Worker("linen", `${__dirname}/vat.js`);
new Worker("linen", `${__dirname}/missing.js`);
new Worker("linen", `${__dirname}/dispatch.js`);
new Worker("linen", `${__dirname}/fold.js`);
export function install(__dirname: string) {
  return new Worker("linen", `${__dirname}/wrong.js`);
}
