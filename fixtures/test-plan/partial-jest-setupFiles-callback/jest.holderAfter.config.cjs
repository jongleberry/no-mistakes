const config = { setupFilesAfterEnv: ["<rootDir>/known.js"] };
const nested = { options: config };
module.exports = () => {
  nested.options.setupFilesAfterEnv.push("<rootDir>/added.js");
  return { ...config };
};
