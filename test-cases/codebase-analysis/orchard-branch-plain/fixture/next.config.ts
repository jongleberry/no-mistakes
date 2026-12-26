const canopy = function () { return { compress: true }; };
export default process.env.CANOPY ? canopy : {};
