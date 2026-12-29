plugins { java }
tasks.test {
    systemProperty("junit.jupiter.extensions.autodetection.enabled", false)
}
