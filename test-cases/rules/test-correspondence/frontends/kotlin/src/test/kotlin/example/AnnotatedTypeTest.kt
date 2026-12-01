package example

@Target(AnnotationTarget.TYPE)
annotation class Marker

class AnnotatedTypeTest {
    fun checkAnnotated(subject: @Marker AnnotatedType) = subject
    fun checkQualified(subject: @Marker example.AnnotatedQualified) = subject
}
