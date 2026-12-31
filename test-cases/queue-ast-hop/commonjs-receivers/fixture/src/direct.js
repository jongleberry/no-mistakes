const mq = require("bullmq");
exports.mail = new mq.Queue("direct");
exports.tags = new Set();
