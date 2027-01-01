const extra = JSON.parse(process.env.EXTRA);
export default { test: { globals: true, include: ["known/**/*.test.js", ...extra] } };
