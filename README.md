# Build Diagnostics for OpenIDEA

[中文文档](README.zh-CN.md)

On-demand **Gradle / Maven / Custom** compiler diagnostics for [OpenIDEA](https://github.com/l0ng-ai/openidea).

When working on legacy Gradle 6, Lombok/MapStruct-heavy, or multi-microservice Java workspaces while keeping OpenIDEA's lightweight Rust `java-analyzer` (instead of running a memory-heavy JVM language server), Build Diagnostics runs your real build compiler on demand and publishes `javac` / Maven errors directly into **editor red squiggles** and the **Problems** view—including unopened files.

## Features

- **Multi-Build-Tool Auto-Detection**:
  - **Gradle**: Automatically prefers `./gradlew` (falls back to `gradle`) and runs `compileJava compileTestJava --continue --console=plain`.
  - **Maven**: Automatically prefers `./mvnw` (falls back to `mvn`) and runs `test-compile -fn -B`.
  - **Custom / Other**: Configure `customCommand` in Settings to run any build tool (Bazel, Ant, SBT, or custom scripts) that outputs standard `javac` or Maven compiler diagnostics.
- **Multi-Module & Multi-Microservice Support**:
  - **Check Current Project** (`Cmd+Option+Shift+B` / `Ctrl+Alt+Shift+B`): Walks up from the active file to the enclosing multi-module root (`settings.gradle`, `gradlew`, `mvnw`, or parent `pom.xml`) and checks the whole project.
  - **Check All Projects in Workspace**: Discovers all top-level independent Gradle/Maven projects in an aggregated multi-repo workspace (pruning nested submodules) and compiles them sequentially with progress and cancellation support.
- **Chinese & English Compiler Output Parsing**:
  - Parses both English (`error:`, `symbol:`, `location:`) and Chinese (`错误:`, `符号:`, `位置:`) `javac` and `maven-compiler-plugin` outputs.
  - Calculates exact UTF-16 highlight ranges from `javac` caret (`^`) lines and includes full symbol/location details on hover.
- **Internationalization (i18n)**:
  - Follows OpenIDEA's UI language dynamically (`zh-CN` and `en`, with English fallback for all other locales).
- **Low Resident Memory**:
  - Runs strictly on demand (no background JVM language server required); add `--no-daemon` to `gradleExtraArgs` to release Gradle memory immediately after each check.

## Capabilities & Security

This plugin declares the following capabilities in `plugin.toml`:

- **`process:sh` (Required, high-risk)**: Used solely to change into the detected project/subproject root directory, optionally export the user-configured `javaHome`, and execute the project's build command (`./gradlew`, `./mvnw`, `gradle`, `mvn`, or the user's `customCommand`). The exact shell command is logged to the `Build Diagnostics` Output channel before execution, and the process is killed immediately if the user cancels the background task.
- **`project.read` (Required)**: Used to locate build files (`settings.gradle`, `pom.xml`, `gradlew`, etc.) in the open workspace and to publish diagnostics to affected files via `diagnostics.publish`.
- **`editor.read` (Optional)**: Used to read the currently focused editor's file path when locating the nearest enclosing project root.
- **`storage` (Optional)**: Used to remember which file paths currently have published diagnostics so stale squiggles are cleanly cleared on subsequent checks or reloads.

## Usage

1. Save your changes (`Cmd+S` / `Ctrl+S`).
2. Trigger a check via any of:
   - Status bar: click **`Build Check`**
   - Shortcut: **`Cmd+Option+Shift+B`** (macOS) / **`Ctrl+Alt+Shift+B`** (Windows/Linux)
   - Context menu: Right-click in editor → **Build Diagnostics**
   - Menu: **Tools → Build Diagnostics**
3. View inline red squiggles in the editor, full file list in **Problems**, and raw compiler logs in **Output → Build Diagnostics**.

## Settings

Configure under **Settings → Plugins → Build Diagnostics**:

| Setting | Default | Description |
| --- | --- | --- |
| `buildTool` | `auto` | `auto`, `gradle`, `maven`, or `custom` |
| `gradleTasks` | `compileJava compileTestJava` | Gradle tasks to execute |
| `gradleExtraArgs` | `--continue --console=plain` | Extra Gradle flags (add `--no-daemon` to avoid keeping a daemon) |
| `mavenGoals` | `test-compile` | Maven goals to execute |
| `mavenExtraArgs` | `-fn -B` | Extra Maven flags |
| `customCommand` | `""` | Custom shell command for other build tools |
| `javaHome` | `""` | Optional `JAVA_HOME` override (e.g., JDK 11 path) |
| `includeWarnings` | `false` | Also publish compiler warnings |

## Building from Source

```sh
rustup target add wasm32-wasip2
cargo test
cargo build --release --target wasm32-wasip2
mkdir -p dist
cp target/wasm32-wasip2/release/openidea_build_diagnostics.wasm dist/plugin.wasm
```

## License

MIT
