resource "aws_sqs_queue" "mail" {
  name = "mail"
}

resource "aws_sqs_queue_policy" "mail" {
  queue_url = aws_sqs_queue.mail.id
  policy    = "{}"
}

output "queue_url" {
  value = aws_sqs_queue.mail.id
}
