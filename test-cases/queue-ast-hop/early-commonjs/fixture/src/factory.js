const { Queue } = require("bullmq");
exports.makeQueue = () => new Queue("mail");
