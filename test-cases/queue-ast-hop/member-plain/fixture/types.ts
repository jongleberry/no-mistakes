import type { Job } from "./worker";
import type * as Local from "./mail.queue";
import type Model from "@app/model";
import type * as Remote from "@app/worker";
import { type Options, makeTags } from "./tags";
import { type Task, makeTags as create } from "@app/tags";
export function useStore() { return { tags: makeTags(), more: create() }; }
import type { Queue } from "bullmq";
