import { Badge } from "@/Badge";
import { cents } from "@/format/index.js";
import { theme } from "@/theme";
import { space } from "@acme/tokens";
import type { Props } from "@/props";

export const Card = (props: Props) => (
  <article {...props} data-meta={[cents, theme, space]}>
    <Badge />
  </article>
);
