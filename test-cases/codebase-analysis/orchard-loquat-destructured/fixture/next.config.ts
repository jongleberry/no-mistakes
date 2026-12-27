const pick = ({ next = { basePath: "/docs" } }) => next;
export default pick({ next: process.env.LIVE ? undefined : {} });
