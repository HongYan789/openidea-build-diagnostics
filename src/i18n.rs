use openidea_plugin::host;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

impl Lang {
    /// Detects the active UI language from OpenIDEA (`host::locale()`).
    /// Supports Chinese (`zh*`) and English (`en*`), falling back to English for all other locales.
    pub fn current() -> Self {
        Self::from_tag(&host::locale())
    }

    pub fn from_tag(tag: &str) -> Self {
        let lower = tag.trim().to_ascii_lowercase();
        if lower == "zh" || lower.starts_with("zh-") || lower.starts_with("zh_") {
            Self::Zh
        } else {
            Self::En
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Zh => "编译诊断",
            Self::En => "Build Diagnostics",
        }
    }

    pub fn status_idle_text(self) -> &'static str {
        match self {
            Self::Zh => "编译检查",
            Self::En => "Build Check",
        }
    }

    pub fn status_idle_tooltip(self) -> &'static str {
        match self {
            Self::Zh => "点击对当前工程执行编译检查",
            Self::En => "Run Build Diagnostics on current project (click to check)",
        }
    }

    pub fn status_building_text(self) -> &'static str {
        match self {
            Self::Zh => "编译中...",
            Self::En => "Building...",
        }
    }

    pub fn status_building_all_text(self) -> &'static str {
        match self {
            Self::Zh => "全量编译中...",
            Self::En => "Building all...",
        }
    }

    pub fn status_ok_text(self) -> &'static str {
        match self {
            Self::Zh => "编译: 通过",
            Self::En => "Build: OK",
        }
    }

    pub fn status_failed_text(self) -> &'static str {
        match self {
            Self::Zh => "编译: 失败",
            Self::En => "Build: Failed",
        }
    }

    pub fn status_errors_text(self, count: usize) -> String {
        match self {
            Self::Zh => format!("编译: {count} 个错误"),
            Self::En => format!("Build: {count} error(s)"),
        }
    }

    pub fn no_open_project(self) -> &'static str {
        match self {
            Self::Zh => "未找到已打开的工程。",
            Self::En => "No open project found.",
        }
    }

    pub fn no_build_tool_detected(self, project_dir: &str) -> String {
        match self {
            Self::Zh => format!(
                "在 {project_dir} 未识别到 Gradle/Maven 工程。如使用其他构建工具，请在「编译诊断」设置中配置「自定义构建命令」。"
            ),
            Self::En => format!(
                "No Gradle/Maven project detected in {project_dir}. Set 'Custom Build Command' in Build Diagnostics settings if you use another build tool."
            ),
        }
    }

    pub fn task_single_title(self, name: &str) -> String {
        match self {
            Self::Zh => format!("编译诊断：{name}"),
            Self::En => format!("Build Diagnostics: {name}"),
        }
    }

    pub fn task_compiling(self, name: &str) -> String {
        match self {
            Self::Zh => format!("正在编译 {name}..."),
            Self::En => format!("Compiling {name}..."),
        }
    }

    pub fn task_all_title(self) -> &'static str {
        match self {
            Self::Zh => "编译诊断：检查工作区全部工程",
            Self::En => "Build Diagnostics: Check All Projects",
        }
    }

    pub fn task_checking_all_tooltip(self, total: u32) -> String {
        match self {
            Self::Zh => format!("正在检查 {total} 个工程..."),
            Self::En => format!("Checking {total} project(s)..."),
        }
    }

    pub fn task_done(self) -> &'static str {
        match self {
            Self::Zh => "完成",
            Self::En => "Done",
        }
    }

    pub fn single_errors_tooltip(self, errors: usize, files: usize, name: &str) -> String {
        match self {
            Self::Zh => format!("{name}：{files} 个文件中存在 {errors} 个错误，点击重新检查。"),
            Self::En => format!("{errors} error(s) in {files} file(s) ({name}). Click to re-check."),
        }
    }

    pub fn single_errors_notify(self, name: &str, errors: usize, files: usize) -> String {
        match self {
            Self::Zh => format!("{name}：在 {files} 个文件中发现 {errors} 个编译错误。"),
            Self::En => format!("{name}: found {errors} compile error(s) across {files} file(s)."),
        }
    }

    pub fn single_errors_summary(self, name: &str, errors: usize, files: usize) -> String {
        match self {
            Self::Zh => format!("{name}：{files} 个文件中存在 {errors} 个错误"),
            Self::En => format!("{name}: {errors} error(s) in {files} file(s)"),
        }
    }

    pub fn single_ok_tooltip(self, name: &str) -> String {
        match self {
            Self::Zh => format!("{name} 编译通过，点击重新检查。"),
            Self::En => format!("{name} compiled cleanly. Click to re-check."),
        }
    }

    pub fn single_ok_notify(self, name: &str) -> String {
        match self {
            Self::Zh => format!("{name}：编译通过，0 个错误。"),
            Self::En => format!("{name}: compile succeeded with 0 errors."),
        }
    }

    pub fn single_ok_summary(self, name: &str) -> String {
        match self {
            Self::Zh => format!("{name}：通过"),
            Self::En => format!("{name}: OK"),
        }
    }

    pub fn single_failed_tooltip(self, name: &str) -> String {
        match self {
            Self::Zh => format!("{name} 编译失败但未解析到 javac 文件错误，请查看 Output 面板。"),
            Self::En => format!("{name} failed without parsed javac errors. See Output tab."),
        }
    }

    pub fn single_failed_notify(self, name: &str, status: Option<i32>) -> String {
        match self {
            Self::Zh => format!(
                "{name}：构建退出码 {status:?}，但未解析到 javac 文件错误。请打开 Output › Build Diagnostics 查看详情。"
            ),
            Self::En => format!(
                "{name}: build exited with {status:?} but no javac file errors were parsed. Open Output › Build Diagnostics for details."
            ),
        }
    }

    pub fn single_failed_summary(self, name: &str) -> String {
        match self {
            Self::Zh => format!("{name}：构建失败（请查看 Output）"),
            Self::En => format!("{name}: build failed (see Output)"),
        }
    }

    pub fn all_errors_tooltip(self, errors: usize, files: usize, total: u32) -> String {
        match self {
            Self::Zh => format!("共 {total} 个工程：{files} 个文件中存在 {errors} 个错误。"),
            Self::En => format!("{errors} error(s) in {files} file(s) across {total} project(s)."),
        }
    }

    pub fn all_errors_notify(self, total: u32, errors: usize, files: usize) -> String {
        match self {
            Self::Zh => format!("已检查 {total} 个工程：在 {files} 个文件中发现 {errors} 个编译错误。"),
            Self::En => format!("Checked {total} project(s): {errors} error(s) in {files} file(s)."),
        }
    }

    pub fn all_errors_summary(self, errors: usize, files: usize) -> String {
        match self {
            Self::Zh => format!("{files} 个文件中存在 {errors} 个错误"),
            Self::En => format!("{errors} error(s) in {files} file(s)"),
        }
    }

    pub fn all_failed_tooltip(self) -> &'static str {
        match self {
            Self::Zh => "部分工程构建失败但未解析到 javac 错误，请查看 Output 面板。",
            Self::En => "Some projects failed without parsed javac errors. See Output tab.",
        }
    }

    pub fn all_failed_notify(self, failed: usize) -> String {
        match self {
            Self::Zh => format!("{failed} 个工程构建失败且未解析到 javac 错误，请查看 Output › Build Diagnostics。"),
            Self::En => format!("{failed} project(s) failed without javac errors. Check Output › Build Diagnostics."),
        }
    }

    pub fn all_failed_summary(self, failed: usize) -> String {
        match self {
            Self::Zh => format!("{failed} 个工程构建失败（请查看 Output）"),
            Self::En => format!("{failed} project(s) failed (see Output)"),
        }
    }

    pub fn all_ok_tooltip(self, total: u32) -> String {
        match self {
            Self::Zh => format!("全部 {total} 个工程编译通过。"),
            Self::En => format!("All {total} project(s) compiled cleanly."),
        }
    }

    pub fn all_ok_notify(self, total: u32) -> String {
        match self {
            Self::Zh => format!("全部 {total} 个工程编译通过，0 个错误。"),
            Self::En => format!("All {total} project(s) compiled cleanly with 0 errors."),
        }
    }

    pub fn all_ok_summary(self, total: u32) -> String {
        match self {
            Self::Zh => format!("全部 {total} 个工程：通过"),
            Self::En => format!("All {total} project(s): OK"),
        }
    }

    pub fn cleared_notify(self, count: usize) -> String {
        match self {
            Self::Zh => format!("已清除 {count} 个文件的编译诊断红线。"),
            Self::En => format!("Cleared Build Diagnostics from {count} file(s)."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_chinese_english_and_fallback_locales() {
        assert_eq!(Lang::from_tag("zh-CN"), Lang::Zh);
        assert_eq!(Lang::from_tag("zh-Hans"), Lang::Zh);
        assert_eq!(Lang::from_tag("zh_CN"), Lang::Zh);
        assert_eq!(Lang::from_tag("zh"), Lang::Zh);

        assert_eq!(Lang::from_tag("en"), Lang::En);
        assert_eq!(Lang::from_tag("en-US"), Lang::En);
        // Any other language falls back to English.
        assert_eq!(Lang::from_tag("ja"), Lang::En);
        assert_eq!(Lang::from_tag("fr-FR"), Lang::En);
        assert_eq!(Lang::from_tag("de"), Lang::En);
        assert_eq!(Lang::from_tag(""), Lang::En);
    }

    #[test]
    fn follows_host_locale_changes() {
        let host = openidea_plugin::mock::MockHost::install();

        host.set_locale("zh-CN");
        assert_eq!(Lang::current(), Lang::Zh);
        assert_eq!(Lang::current().title(), "编译诊断");

        host.set_locale("en-US");
        assert_eq!(Lang::current(), Lang::En);
        assert_eq!(Lang::current().title(), "Build Diagnostics");

        host.set_locale("ja-JP");
        assert_eq!(Lang::current(), Lang::En);
        assert_eq!(Lang::current().title(), "Build Diagnostics");
    }
}
