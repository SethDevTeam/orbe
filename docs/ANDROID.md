# Android

`just android` builds a debug APK with Dioxus.

```bash
just android
# → target/dx/orbe-api/debug/android/app/app/build/outputs/apk/debug/app-debug.apk
```

## Requirements (verified on this machine)

| Need | Why | Value here |
|---|---|---|
| `ANDROID_HOME` | SDK root | `/opt/android-sdk` |
| `ANDROID_NDK_HOME` / `NDK_HOME` | native toolchain | `/opt/android-ndk` (r30) |
| `JAVA_HOME` | Gradle 9 rejects JDK 27 class files | `/usr/lib/jvm/java-17-openjdk` |
| SDK platform | the Dioxus template pins `compileSdk 34` | `platforms;android-34` + `build-tools;34.0.0` |
| Rust targets | | `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android` |

Install the missing SDK pieces with the command-line tools (they land root-owned — make them
readable afterwards or Gradle reports "SDK directory is not writable"):

```bash
sudo env JAVA_HOME=/usr/lib/jvm/java-17-openjdk \
  /opt/android-sdk/cmdline-tools/latest/bin/sdkmanager --sdk_root=/opt/android-sdk \
  "platforms;android-34" "build-tools;34.0.0"
sudo chmod -R a+rX /opt/android-sdk/platforms/android-34 /opt/android-sdk/build-tools/34.0.0
```

## Gotchas we already hit

- **JDK 27 → Gradle fails** with `Unsupported class file major version 71`. Use JDK 17.
- **Root-owned SDK components** → "The SDK directory is not writable". `chmod -R a+rX` fixes it.
- The APK is a debug build; a release APK needs a signing config (not set up yet).

The web/PWA is the MVP surface; Android exists to prove the code is cross-platform.
