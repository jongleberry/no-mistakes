import { Worker } from "bullmq";
new Worker("linen", `${__dirname}/vat.js`);
new Worker("linen", `${__dirname}/missing.js`);
