import { serve } from "bun";
import page from "./page.html";
serve({ routes: { "/": page } });
