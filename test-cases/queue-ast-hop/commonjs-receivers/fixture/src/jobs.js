const { Queue } = require("bullmq");
const mail = new Queue("mail");
const tags = new Set();
module.exports = { mail, tags };
