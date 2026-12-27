const pick = (config = { compress: true }) => config;
export default pick(process.env.LIVE ? undefined : {});
