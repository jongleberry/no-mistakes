import { currentTemp } from "../../lib/server-data";
export const load = () => ({ degrees: currentTemp() });
