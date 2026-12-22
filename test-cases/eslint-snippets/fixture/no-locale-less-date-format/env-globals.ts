export const directUndefined = new Date().toLocaleDateString(undefined, { month: "short" });
const createdAt = new Date();
export const constUndefined = createdAt.toLocaleDateString(undefined, { month: "short" });
export const explicitLocale = new Date().toLocaleDateString("en-US", { month: "short" });

export function shadowedParam(undefined: string) {
  return new Date().toLocaleDateString(undefined, { month: "short" });
}

export function shadowedConst() {
  const undefined = "en-US";
  return new Date().toLocaleDateString(undefined, { month: "short" });
}

export const intlMissing = new Intl.DateTimeFormat();
export const intlExplicit = new Intl.DateTimeFormat("en-US");
