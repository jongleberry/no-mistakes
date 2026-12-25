import { defineConfig } from 'vitest/config'

const unit = defineConfig({ test: { include: ['src/**/*.test.ts'] } })
const checks = defineConfig({ test: { include: ['checks/**/*.check.ts'] } })

export default process.env.CHECKS ? checks : unit
