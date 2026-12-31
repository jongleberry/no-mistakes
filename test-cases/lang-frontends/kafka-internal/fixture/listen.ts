import { Kafka } from 'kafkajs'

const consumer = new Kafka({ brokers: [] }).consumer({ groupId: 'audit' })
await consumer.subscribe({ topics: ['__consumer_offsets', '__transaction_state', 'events'] })
