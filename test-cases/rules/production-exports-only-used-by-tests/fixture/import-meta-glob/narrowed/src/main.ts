export const pages = import.meta.glob("**/pages/*.ts", { import: "default" });
export const widgets = import.meta.glob("**/widgets/*.ts");

// Quiet: neither glob can load code, whatever the option does.
export const icons = import.meta.glob("**/*.{png,svg}");
export const photos = import.meta.glob("./photos/*.{png,svg}", { caseSensitive: false });

// Unanalyzable: one of the extensions is code.
export const cards = import.meta.glob("**/cards/*.{svg,tsx}");
export const notes = import.meta.glob("./notes/*.{md,mts}", { caseSensitive: false });
