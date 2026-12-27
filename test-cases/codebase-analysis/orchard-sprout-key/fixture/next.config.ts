const missing = undefined;
const alias = (missing);
const pick = ({ next = { basePath: "/docs" } }) => next;
export default pick({ next: alias });
