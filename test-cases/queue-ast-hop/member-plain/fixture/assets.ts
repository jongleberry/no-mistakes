import defaults from "./defaults.json";
import * as styles from "./styles.css";
import theme from "@app/theme.scss";
import * as logo from "@app/logo.svg";
export function useStore() { return { tags: new Set(), defaults, styles, theme, logo }; }
