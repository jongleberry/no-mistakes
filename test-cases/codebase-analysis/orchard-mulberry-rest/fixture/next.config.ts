const pick = ([mode, ...configs]) => configs[0];
export default pick(["dev", ...getConfigs()]);
