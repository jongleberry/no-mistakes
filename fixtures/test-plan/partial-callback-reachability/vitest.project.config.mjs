export default () => { const projects = [{ test: { include: ["known/**/*.test.js"], setupFiles: ["./test/setup.ts"] } }]; console.log("running"); return { test: { projects } }; };
