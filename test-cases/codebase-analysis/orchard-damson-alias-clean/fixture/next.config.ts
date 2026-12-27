const more = { next: { basePath: "/docs" } };
const pick = ({ basePath, next, ...config }) => config.next;
export default pick({ basePath: "", ...more });
