type Paint = (shade: string) => string;
export const paint = ((shade: string) => shade) as Paint;
export const tint = (function (shade: string) { return shade; }) satisfies Paint;
