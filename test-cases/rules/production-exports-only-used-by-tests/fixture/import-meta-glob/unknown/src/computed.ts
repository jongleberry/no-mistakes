const folder = "pages";

export const pages = import.meta.glob(`./${folder}/*.ts`);
