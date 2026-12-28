resource "aws_sqs_queue" "mail" {}
output "visible" { value = aws_sqs_queue.mail.url }
