const { Worker: Consumer } = require("bullmq");
const { run } = require("./processor");
new Consumer("mail", run);
const mq = require("bullmq");
new mq.Worker("direct", async () => {});
