const key = "preview";
const pick = ({ [key]: config }) => config;
export default pick({ next: { basePath: "/docs" }, preview: {} });
