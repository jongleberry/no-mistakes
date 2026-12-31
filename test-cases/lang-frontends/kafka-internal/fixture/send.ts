import { Kafka } from 'kafkajs'

const producer = new Kafka({ brokers: [] }).producer()
await producer.send({ topic: '__consumer_offsets', messages: [] })
await producer.send({ topic: '__transaction_state', messages: [] })
