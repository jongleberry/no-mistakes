const key = process.env.MODE;
const pick = ({ [key]: config }) => config;
export default pick({ next: { basePath: "/docs" }, preview: {} });
