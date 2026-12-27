import { withPollen } from "pollen-tools";
const canopy = process.env.CANOPY && withPollen(Object.assign({}, { compress: true }));
export default canopy || {};
