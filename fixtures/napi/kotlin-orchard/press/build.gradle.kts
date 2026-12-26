plugins { kotlin("multiplatform") version "2.0.0" }
repositories { mavenCentral() }
kotlin {
    jvm()
    if (project.hasProperty("desktop")) jvm("desktop")
    sourceSets.commonTest.dependencies { implementation(kotlin("test")) }
}
