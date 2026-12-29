const base = { exclude: [] };
function copy() { return { ...base }; }
copy().exclude.push("**/.git/**", "**/node_modules/**");
export default { test: { ...base } };
