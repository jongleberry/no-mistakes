const Worker = require("bullmq").Worker;
const processor = require("./processor");
new Worker("mail", processor.run);
