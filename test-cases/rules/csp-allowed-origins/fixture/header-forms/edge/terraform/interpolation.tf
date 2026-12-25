resource "aws_cloudfront_response_headers_policy" "site" {
  name = "site"
  security_headers_config {
    content_security_policy {
      override                = true
      content_security_policy = "default-src 'self'; img-src https://cdn.example.com; connect-src 'self' ${join(" ", var.api_origins)}"
    }
  }
}
