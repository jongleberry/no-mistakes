plugins { java }
tasks.test {
    systemProperty("junit.jupiter.extensions.autodetection.enabled", true)
}
tasks.register<Test>("isolatedTest") {
    systemProperty("junit.jupiter.extensions.autodetection.enabled", false)
}
