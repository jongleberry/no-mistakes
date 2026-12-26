const more = { next: { basePath: "/docs" } };
const pick = ({ basePath, ...config }) => config.next;
export default pick({ basePath: "", ...more });
