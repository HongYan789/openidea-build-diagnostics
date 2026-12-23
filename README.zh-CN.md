# Build Diagnostics（OpenIDEA 编译诊断插件）

[English Documentation](README.md)

面向 [OpenIDEA](https://github.com/l0ng-ai/openidea) 的按需 **Gradle / Maven / 自定义构建** 编译诊断插件。

当你在 OpenIDEA 中保留低内存的 Rust `java-analyzer`（不常驻高内存 JVM 语言服务器），但遇到老版本 Gradle 6、Lombok/MapStruct 或多微服务聚合工程静态分析漏报时，本插件可按需调用真实编译器并将 `javac` / Maven 报错直接渲染为**编辑器红波浪线**和 **Problems 面板列表**（包括未打开的文件）。

## 核心特性

- **多构建工具自动识别**：
  - **Gradle**：自动优先 `./gradlew`（回退 `gradle`），默认执行 `compileJava compileTestJava --continue --console=plain`。
  - **Maven**：自动优先 `./mvnw`（回退 `mvn`），默认执行 `test-compile -fn -B`。
  - **其他构建工具**：支持在设置中配置 `customCommand`（兼容 Bazel / Ant / SBT 或自定义脚本）。
- **多模块 & 多微服务工作区支持**：
  - **检查当前工程**（`Cmd+Option+Shift+B` / `Ctrl+Alt+Shift+B`）：自动向上定位所属多模块工程根（`settings.gradle` / `gradlew` / `mvnw` / 父 `pom.xml`）并整体编译。
  - **检查工作区全部工程**：自动发现聚合目录下的所有独立微服务工程（跳过已包含的子模块），带进度条依次编译并支持随时取消。
- **中英文报错精准解析**：同时兼容中文（`错误:` / `符号:` / `位置:`）和英文（`error:` / `symbol:` / `location:`）输出，结合 `^` 精准定位高亮区间并在悬停时展示完整符号/位置信息。
- **国际化**：实时跟随 OpenIDEA 语言切换（支持简体中文与英文，其他语言自动兜底英文）。

## 权限说明

- **`process:sh`（必需，高风险）**：仅用于切换到识别出的工程根目录、按需导出用户配置的 `javaHome`，并执行工程构建命令（`./gradlew`、`./mvnw`、`gradle`、`mvn` 或用户自定义的 `customCommand`）。执行前会在 `Output → Build Diagnostics` 打印完整命令，取消任务时立即终止子进程。
- **`project.read`（必需）**：用于扫描工程构建文件，并通过 `diagnostics.publish` 将编译错误发布到编辑器和 Problems 面板。
- **`editor.read`（可选）**：用于获取当前打开文件路径以定位所属工程根目录。
- **`storage`（可选）**：用于记录已发布诊断的文件路径，以便在重新检查或清除时自动清理旧红线。

## 使用方法

1. 保存代码（`Cmd+S` / `Ctrl+S`）。
2. 通过以下任一方式触发检查：
   - 点击左下角状态栏 **`编译检查`**（英文界面为 `Build Check`）
   - 快捷键 **`Cmd+Option+Shift+B`**（macOS）/ **`Ctrl+Alt+Shift+B`**（Windows/Linux）
   - 编辑器右键菜单 → **编译诊断**
   - 顶部菜单 **Tools → 编译诊断**
3. 在代码编辑区查看红线及悬停提示、在底部 **Problems** 面板查看全工程报错文件列表、在 **Output → Build Diagnostics** 查看原始编译日志。
