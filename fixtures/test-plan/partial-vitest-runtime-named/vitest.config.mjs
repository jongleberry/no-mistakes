const extra = JSON.parse(process.env.EXTRA);
const named = { test: { name: "named", globals: true, include: ["known/**/*.test.js", ...extra] } };
export default { test: { projects: [named] } };
