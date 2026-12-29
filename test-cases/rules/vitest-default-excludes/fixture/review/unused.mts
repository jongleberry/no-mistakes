const base = { exclude: [] };
function unused(flag) {
  if (flag) return { ...base };
}
export default { test: { ...base } };
