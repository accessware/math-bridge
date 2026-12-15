// The Kotlin of math-bridge, written by UniFFI from the Rust library in
// ../uniffi, and its tests. `gradle test` builds the library, writes the
// Kotlin, and runs the tests on the JVM. On Android the same Kotlin goes with
// the library built for each Android target.

import org.gradle.internal.os.OperatingSystem

plugins {
	kotlin("jvm") version "2.5.0"
}

repositories {
	mavenCentral()
}

dependencies {
	implementation("net.java.dev.jna:jna:5.19.1")
	testImplementation(kotlin("test"))
}

val bindings = rootDir.parentFile
val release = bindings.resolve("target/release")
val generated = layout.buildDirectory.dir("generated/uniffi")
val os = OperatingSystem.current()
val library = when {
	os.isWindows -> "mathbridge_uniffi.dll"
	os.isMacOsX -> "libmathbridge_uniffi.dylib"
	else -> "libmathbridge_uniffi.so"
}

val buildLibrary by tasks.registering(Exec::class) {
	workingDir = bindings
	commandLine("cargo", "build", "--release", "--locked", "-p", "math-bridge-uniffi")
}

val writeKotlin by tasks.registering(Exec::class) {
	dependsOn(buildLibrary)
	workingDir = bindings
	outputs.dir(generated)
	commandLine(
		"cargo", "run", "--release", "--locked", "-p", "uniffi-bindgen", "--",
		"generate", "--library", release.resolve(library).path,
		"--language", "kotlin", "--no-format", "--out-dir", generated.get().asFile.path,
	)
}

sourceSets.main {
	kotlin.srcDir(writeKotlin)
}

tasks.test {
	useJUnitPlatform()
	systemProperty("jna.library.path", release.path)
	jvmArgs("--enable-native-access=ALL-UNNAMED")
}
