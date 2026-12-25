export const pages = import.meta.glob("@pages/*.ts");
export const badges = import.meta.glob("@badges/*.tsx", { import: "badge" });
// Every match counts as loaded, so this glob holds nothing back.
export const styles = import.meta.glob(["./styles/*.mts", "!@styles/draft.mts"]);
