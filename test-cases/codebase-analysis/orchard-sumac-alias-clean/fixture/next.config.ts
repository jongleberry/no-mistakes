const extra = { compress: true };
const wrap = options => ({ ...options, ...extra });
export default wrap({});
