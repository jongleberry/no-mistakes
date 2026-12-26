const canopy = { compress: true };
const pear = canopy;
export default process.env.CANOPY ? pear : {};
