plugins { kotlin("multiplatform") version "2.0.0" }
repositories { mavenCentral() }
kotlin {
    jvm(project.name)
    sourceSets.commonTest.dependencies { implementation(kotlin("test")) }
}
