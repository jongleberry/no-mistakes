const { Queue } = require("bullmq");
module.exports.solo = new Queue("named");
