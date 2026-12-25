import { read } from "@example/db";

export default { item: (id: string) => read(id) };
