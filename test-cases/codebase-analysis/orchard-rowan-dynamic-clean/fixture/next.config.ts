const key = process.env.MODE;
const pick = ({ [key]: config }) => ({ compress: true });
export default pick({ next: { basePath: "/docs" }, preview: {} });
