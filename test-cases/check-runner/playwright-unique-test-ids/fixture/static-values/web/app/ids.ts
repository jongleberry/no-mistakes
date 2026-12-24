export const SHARED = "shared";
export const SHARED_IDS = { open: "imported-member", other: "imported-other-member" } as const;
export const importedId = () => "imported-helper";

const LATER = "exported-later";
export { LATER };

export const PROP_NAMED = "prop-named";
export const MAP = { only: "prop-map" };

export const TABLE = { save: "exported-any" };
TABLE.save = window.name;
