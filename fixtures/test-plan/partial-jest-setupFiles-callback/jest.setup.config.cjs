module.exports = () => {
  const files = ["<rootDir>/known.js"];
  const n = files.push("<rootDir>/added.js");
  return { setupFilesAfterEnv: files };
};
