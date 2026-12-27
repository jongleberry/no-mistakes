let SEND = 'send-email';
export default (job) => {
  if (job.name === SEND) return send(job.data);
};
