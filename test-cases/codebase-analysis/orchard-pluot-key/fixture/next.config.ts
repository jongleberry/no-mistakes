const pick = (...{ [process.env.INDEX]: config }) => config;
export default pick({ basePath: "/docs" });
