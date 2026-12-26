const canopy = { basePath: "/docs" };
const pear = canopy;
export default process.env.CANOPY ? pear : {};
