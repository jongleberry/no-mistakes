const pick = ({ next = { compress: true } }) => next;
export default pick({ next: process.env.LIVE ? undefined : {} });
