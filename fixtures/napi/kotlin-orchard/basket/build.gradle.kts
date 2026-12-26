plugins { kotlin("multiplatform") version "2.0.0" }
repositories { mavenCentral() }
kotlin {
    jvm()
    val desktop = jvm("desktop")
    sourceSets.commonTest.dependencies { implementation(kotlin("test")) }
}
