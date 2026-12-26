plugins { kotlin("multiplatform") version "2.0.0" }
repositories { mavenCentral() }
kotlin {
    jvm()
    jvm("desktop")
    sourceSets.commonTest.dependencies { implementation(kotlin("test")) }
}
