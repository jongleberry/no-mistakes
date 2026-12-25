export const parse = (text: string) => Number(text);
export const convert = (amount: number) => amount * parse("2");
export const fetchRate = async () => 1;
