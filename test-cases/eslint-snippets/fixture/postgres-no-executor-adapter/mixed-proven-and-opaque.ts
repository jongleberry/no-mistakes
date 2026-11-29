import { read } from "@example/db";
declare const moduleName: string;
declare const enabled: boolean;
const { read: unknownRead } = require(moduleName);

consume(enabled ? read : unknownRead);
consume(unknownRead && read);
consume(unknownRead || read);
consume(unknownRead ?? read);
consume((enabled ? read : unknownRead).bind(null));
consume(false && unknownRead);
consume(unknownRead);
