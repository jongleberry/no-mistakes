const pick = (config = { basePath: "/docs" }) => config;
export default pick(process.env.LIVE ? undefined : {});
