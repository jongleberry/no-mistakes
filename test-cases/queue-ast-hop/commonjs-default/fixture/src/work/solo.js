const { Worker } = require("bullmq");
new Worker("solo", async job => {});
