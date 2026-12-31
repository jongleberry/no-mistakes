export default function make(o) {
  return {
    setupFiles: ["<rootDir>/setup/a.js"],
    ...o,
  };
}
