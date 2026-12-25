const pages = import.meta.glob<{ title: string }>("./pages/*.ts", { eager: true });

export const titles = Object.values(pages).map((page) => page.title);
