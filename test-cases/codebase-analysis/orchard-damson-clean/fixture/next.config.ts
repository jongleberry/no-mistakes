const pick = ({ basePath, ...config }) => config.next;
export default pick({ basePath: "", ...{ next: { basePath: "/docs" } }, next: {} });
