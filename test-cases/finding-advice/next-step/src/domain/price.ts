import { a } from "./a";

import { rate } from "./rate";
export const price = a + rate;
export const load = () => fetch("/prices");
