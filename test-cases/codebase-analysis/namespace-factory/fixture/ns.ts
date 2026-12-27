import * as styles from "./styles";
export const a = styles.button(2);
export const b = styles.plain(2);
export const d = styles.replaced(2);
export function shadow(styles: any) { return styles.button(3); }
export function computed(key: string) { return styles[key](4); }
