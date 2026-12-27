const pick = (...configs) => configs[process.env.INDEX];
export default pick({}, { compress: true });
