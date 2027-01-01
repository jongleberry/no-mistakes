const make = () => { const c = { test: { include: ["known/**/*.test.js"], setupFiles: ["./test/setup.ts"] } }; console.log("running"); return c; };
export default make;
