export default () => {
const list = ["<rootDir>/known.js"];
list.push("<rootDir>/added.js");
return { setupFiles: list };
};
