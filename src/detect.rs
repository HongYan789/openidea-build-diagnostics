use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildToolPreference {
    Auto,
    Gradle,
    Maven,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DetectedTool {
    Gradle { use_wrapper: bool },
    Maven { use_wrapper: bool },
    Custom(String),
}

#[derive(Clone, Debug)]
pub struct BuildConfig {
    pub tool_preference: BuildToolPreference,
    pub gradle_tasks: String,
    pub gradle_extra_args: String,
    pub maven_goals: String,
    pub maven_extra_args: String,
    pub custom_command: String,
    pub java_home: String,
    pub include_warnings: bool,
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            tool_preference: BuildToolPreference::Auto,
            gradle_tasks: "compileJava compileTestJava".to_owned(),
            gradle_extra_args: "--continue --console=plain".to_owned(),
            maven_goals: "test-compile".to_owned(),
            maven_extra_args: "-fn -B".to_owned(),
            custom_command: String::new(),
            java_home: String::new(),
            include_warnings: false,
        }
    }
}

/// Finds the enclosing multi-module project root for `active_file` inside `workspace_root`.
///
/// Prefers the highest ancestor (still within `workspace_root`) that has a root build marker
/// (`settings.gradle`, `settings.gradle.kts`, `gradlew`, `mvnw`, or `pom.xml`), so editing a file
/// in a submodule (e.g. `jzt-user-cc/jzt-user-server/...`) compiles the whole `jzt-user-cc` project.
pub fn find_nearest_project_root<F>(
    workspace_root: &str,
    active_file: Option<&str>,
    mut exists: F,
) -> String
where
    F: FnMut(&str) -> bool,
{
    let ws = trim_trailing_slash(workspace_root);
    let Some(file) = active_file else {
        return ws.to_owned();
    };

    let start_dir = parent_dir(file).unwrap_or(ws);
    if !is_within(start_dir, ws) {
        return ws.to_owned();
    }

    let mut ancestors = Vec::new();
    let mut cur = start_dir;
    loop {
        ancestors.push(cur);
        if cur == ws {
            break;
        }
        match parent_dir(cur) {
            Some(p) if is_within(p, ws) => cur = p,
            _ => break,
        }
    }

    // Walk from outermost (closest to workspace_root) down to innermost so a multi-module root
    // like `yjj/jzt-user-cc` wins over its submodule `yjj/jzt-user-cc/jzt-user-server`.
    let primary_markers = ["settings.gradle", "settings.gradle.kts", "gradlew", "mvnw", "pom.xml"];
    for dir in ancestors.iter().rev() {
        if primary_markers.iter().any(|m| exists(&join_path(dir, m))) {
            return (*dir).to_owned();
        }
    }

    let secondary_markers = ["build.gradle", "build.gradle.kts"];
    for dir in ancestors.iter().rev() {
        if secondary_markers.iter().any(|m| exists(&join_path(dir, m))) {
            return (*dir).to_owned();
        }
    }

    ws.to_owned()
}

/// Given absolute paths of build marker files discovered in a workspace, returns top-level
/// independent project roots (pruning submodules that live inside a parent project root).
pub fn prune_to_top_level_roots(marker_files: &[String]) -> Vec<String> {
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    for file in marker_files {
        if let Some(dir) = parent_dir(file) {
            dirs.insert(trim_trailing_slash(dir).to_owned());
        }
    }

    let mut top_level: Vec<String> = Vec::new();
    // BTreeSet yields shorter/parent paths before their descendants.
    for dir in dirs {
        let is_child = top_level.iter().any(|root| is_strict_descendant(&dir, root));
        if !is_child {
            top_level.push(dir);
        }
    }
    top_level
}

/// Determines which build tool to run in `project_dir`.
pub fn detect_tool<F>(project_dir: &str, config: &BuildConfig, mut exists: F) -> Option<DetectedTool>
where
    F: FnMut(&str) -> bool,
{
    match config.tool_preference {
        BuildToolPreference::Custom => {
            let cmd = config.custom_command.trim();
            if cmd.is_empty() { None } else { Some(DetectedTool::Custom(cmd.to_owned())) }
        }
        BuildToolPreference::Gradle => {
            let use_wrapper = exists(&join_path(project_dir, "gradlew"));
            Some(DetectedTool::Gradle { use_wrapper })
        }
        BuildToolPreference::Maven => {
            let use_wrapper = exists(&join_path(project_dir, "mvnw"));
            Some(DetectedTool::Maven { use_wrapper })
        }
        BuildToolPreference::Auto => {
            if !config.custom_command.trim().is_empty() {
                return Some(DetectedTool::Custom(config.custom_command.trim().to_owned()));
            }
            if exists(&join_path(project_dir, "gradlew")) {
                return Some(DetectedTool::Gradle { use_wrapper: true });
            }
            if exists(&join_path(project_dir, "settings.gradle"))
                || exists(&join_path(project_dir, "settings.gradle.kts"))
                || exists(&join_path(project_dir, "build.gradle"))
                || exists(&join_path(project_dir, "build.gradle.kts"))
            {
                return Some(DetectedTool::Gradle { use_wrapper: false });
            }
            if exists(&join_path(project_dir, "mvnw")) {
                return Some(DetectedTool::Maven { use_wrapper: true });
            }
            if exists(&join_path(project_dir, "pom.xml")) {
                return Some(DetectedTool::Maven { use_wrapper: false });
            }
            None
        }
    }
}

/// Builds a POSIX `sh -c` script that runs the detected build tool inside `project_dir`.
pub fn build_shell_script(project_dir: &str, tool: &DetectedTool, config: &BuildConfig) -> String {
    let mut parts = Vec::new();
    parts.push(format!("cd {}", shell_quote(project_dir)));

    let java_home = config.java_home.trim();
    if !java_home.is_empty() {
        parts.push(format!("export JAVA_HOME={}", shell_quote(java_home)));
        parts.push("export PATH=\"$JAVA_HOME/bin:$PATH\"".to_owned());
    }

    let cmd = match tool {
        DetectedTool::Gradle { use_wrapper } => {
            let bin = if *use_wrapper { "./gradlew" } else { "gradle" };
            format!("{} {} {}", bin, config.gradle_tasks.trim(), config.gradle_extra_args.trim())
                .trim()
                .to_owned()
        }
        DetectedTool::Maven { use_wrapper } => {
            let bin = if *use_wrapper { "./mvnw" } else { "mvn" };
            format!("{} {} {}", bin, config.maven_goals.trim(), config.maven_extra_args.trim())
                .trim()
                .to_owned()
        }
        DetectedTool::Custom(custom) => custom.clone(),
    };

    parts.push(cmd);
    parts.join(" && ")
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn trim_trailing_slash(p: &str) -> &str {
    if p == "/" { p } else { p.trim_end_matches('/') }
}

fn parent_dir(p: &str) -> Option<&str> {
    let trimmed = trim_trailing_slash(p);
    let idx = trimmed.rfind('/')?;
    if idx == 0 { Some("/") } else { Some(&trimmed[..idx]) }
}

fn join_path(dir: &str, name: &str) -> String {
    let d = trim_trailing_slash(dir);
    if d == "/" { format!("/{name}") } else { format!("{d}/{name}") }
}

fn is_within(path: &str, root: &str) -> bool {
    let p = trim_trailing_slash(path);
    let r = trim_trailing_slash(root);
    p == r || is_strict_descendant(p, r)
}

fn is_strict_descendant(path: &str, root: &str) -> bool {
    let p = trim_trailing_slash(path);
    let r = trim_trailing_slash(root);
    if r == "/" {
        p.len() > 1 && p.starts_with('/')
    } else {
        p.starts_with(r) && p.as_bytes().get(r.len()) == Some(&b'/')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_enclosing_multi_module_root_in_aggregated_workspace() {
        let existing: BTreeSet<&str> = [
            "/work/yjj/jzt-user-cc/settings.gradle",
            "/work/yjj/jzt-user-cc/gradlew",
            "/work/yjj/jzt-user-cc/jzt-user-server/build.gradle",
            "/work/yjj/jzt-order-cc/pom.xml",
        ]
        .into_iter()
        .collect();

        let root = find_nearest_project_root(
            "/work/yjj",
            Some("/work/yjj/jzt-user-cc/jzt-user-server/src/main/java/Foo.java"),
            |p| existing.contains(p),
        );
        assert_eq!(root, "/work/yjj/jzt-user-cc");
    }

    #[test]
    fn prunes_submodules_to_top_level_microservice_roots() {
        let markers = vec![
            "/work/yjj/jzt-user-cc/settings.gradle".to_owned(),
            "/work/yjj/jzt-user-cc/jzt-user-api/build.gradle".to_owned(),
            "/work/yjj/jzt-user-cc/jzt-user-server/build.gradle".to_owned(),
            "/work/yjj/jzt-order-cc/pom.xml".to_owned(),
            "/work/yjj/jzt-order-cc/order-api/pom.xml".to_owned(),
        ];

        let roots = prune_to_top_level_roots(&markers);
        assert_eq!(roots, vec!["/work/yjj/jzt-order-cc", "/work/yjj/jzt-user-cc"]);
    }

    #[test]
    fn builds_shell_script_with_java_home_and_quoting() {
        let mut cfg = BuildConfig::default();
        cfg.java_home = "/Library/Java/JavaVirtualMachines/jdk-11.jdk/Contents/Home".to_owned();
        let script = build_shell_script(
            "/work/yjj/jzt-user-cc",
            &DetectedTool::Gradle { use_wrapper: true },
            &cfg,
        );
        assert!(script.contains("cd '/work/yjj/jzt-user-cc'"));
        assert!(script.contains("export JAVA_HOME='/Library/Java/JavaVirtualMachines/jdk-11.jdk/Contents/Home'"));
        assert!(script.contains("./gradlew compileJava compileTestJava --continue --console=plain"));
    }
}
