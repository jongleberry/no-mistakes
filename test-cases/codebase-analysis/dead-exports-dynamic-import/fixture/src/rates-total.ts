import { convert, fetchRate } from "./rates";

export const ratesTotal = async () => convert(await fetchRate());
