declare const dir: string;
export const modules = import.meta.glob(`./modules/${dir}.ts`);
