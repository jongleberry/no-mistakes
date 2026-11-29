package mail
func raw() {
    _ = Writer{Topic: `raw.go.publish`}
    _ = `C:\\`
    _ = `C:\`
    consumer.SubscribeTopics([]string{`raw.go.consume`, `^ghost.*`}, nil)
    _ = Writer{Topic: `ghost.prefix` + suffix}
    _ = Writer{Topic: `ghost.slice`[offset:]}
    _ = Writer{Topic: `ghost.
multiline`}
    _ = `consumer.SubscribeTopics([]string{
consumer.SubscribeTopics([]string{
consumer.SubscribeTopics([]string{"ghost"}, nil)`
}
