import { fragment } from "./read";
import { fragment as control } from "./control";
import { fragment as aliased } from "./alias";
fragment.append(" WHERE true");
control.append(" WHERE true");
aliased.append(" WHERE true");
