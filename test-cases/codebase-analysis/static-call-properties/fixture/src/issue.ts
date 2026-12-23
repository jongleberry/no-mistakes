// The rows a regex reader gets wrong.
export const nested = new Setting({ fields: { key: "nested" }, key: "real" });
// new Setting({ key: "gone" })
export const template = new Setting({ key: `templated` });
const settingKey = "from-const";
export const constant = new Setting({ key: settingKey });
export const namespace = defineNamespace({ namespace: "uploads" });
export const spread = new Setting({ ...defaults, label: "x" });
export const unresolved = new Setting({ key: makeKey() });
export const other = new Widget({ key: "not-requested" });
