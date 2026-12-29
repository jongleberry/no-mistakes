import { file as read } from "bun";
await read("data.txt").text();
