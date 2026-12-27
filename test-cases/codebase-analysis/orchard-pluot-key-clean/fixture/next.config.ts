const pick = (...{ [process.env.INDEX]: config }) => ({ compress: false });
export default pick({ basePath: "/docs" });
