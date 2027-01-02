import { result as useLabel } from "./consumer";
let unused = () => 1;
unused = () => 2;
export const local = (formatLabel: () => string) => [formatLabel(), unused(), useLabel];
