import axios from "axios";
import { make as imported, makeStore } from "./factories";
const make = () => axios.create();
export const local = make();
export const remote = imported();
export const store = makeStore();
import { uncertain } from "./factories";
export const unknown = uncertain();
