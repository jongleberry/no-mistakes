exports.checkJson = function checkJson() {
  const started = process.cpuUsage();
  let used;
  do {
    used = process.cpuUsage(started);
  } while (used.user + used.system < 5_050_000);
  return "{}";
};
