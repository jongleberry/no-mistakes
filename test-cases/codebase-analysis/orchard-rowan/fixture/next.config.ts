const key = "next";
const pick = ({ [key]: config }) => config;
export default pick({ next: { basePath: "/docs" }, preview: {} });
