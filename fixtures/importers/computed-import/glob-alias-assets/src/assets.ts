export const icons = import.meta.glob("~assets/icons/*.svg");
export const photos = import.meta.glob("~assets/photos/*.{jpg,png}");
export const badges = import.meta.glob("./badges/*.svg", { base: "~assets" });
export const flags = import.meta.glob(["./flags/*.svg", "!~assets/old/*.svg"]);
