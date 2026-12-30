import { result as useLabel } from "./consumer";
const unused = () => 1;
export const local = (formatLabel: () => string) => [formatLabel(), unused(), useLabel];
