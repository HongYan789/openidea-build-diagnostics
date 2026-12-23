mod detect;
mod i18n;
mod parser;

use detect::{
    BuildConfig, BuildToolPreference, DetectedTool, build_shell_script, detect_tool,
    find_nearest_project_root, prune_to_top_level_roots,
};
use i18n::Lang;
use openidea_plugin::{
    Diagnostic, Error, Invocation, NotificationLevel, Plugin, Project, Severity, StatusItem, host,
    register_plugin,
};
use parser::parse_build_output;
use std::collections::{BTreeMap, BTreeSet};

const OUTPUT_CHANNEL: &str = "Build Diagnostics";
const STATUS_ITEM_ID: &str = "status";
const STORAGE_PUBLISHED_KEY: &str = "published_paths";

#[derive(Default)]
struct BuildDiagnosticsPlugin {
    published_paths: BTreeSet<String>,
}

impl BuildDiagnosticsPlugin {
    fn load_published_paths(&mut self) {
        if let Ok(Some(json)) = host::storage::get(STORAGE_PUBLISHED_KEY)
            && let Ok(paths) = serde_json::from_str::<Vec<String>>(&json)
        {
            self.published_paths.extend(paths);
        }
    }

    fn save_published_paths(&self) {
        if let Ok(json) = serde_json::to_string(&self.published_paths) {
            let _ = host::storage::set(STORAGE_PUBLISHED_KEY, &json);
        }
    }

    fn read_config() -> BuildConfig {
        let mut cfg = BuildConfig::default();
        if let Some(tool) = host::setting_string("buildTool") {
            cfg.tool_preference = match tool.as_str() {
                "gradle" => BuildToolPreference::Gradle,
                "maven" => BuildToolPreference::Maven,
                "custom" => BuildToolPreference::Custom,
                _ => BuildToolPreference::Auto,
            };
        }
        if let Some(v) = host::setting_string("gradleTasks")
            && !v.trim().is_empty()
        {
            cfg.gradle_tasks = v;
        }
        if let Some(v) = host::setting_string("gradleExtraArgs") {
            cfg.gradle_extra_args = v;
        }
        if let Some(v) = host::setting_string("mavenGoals")
            && !v.trim().is_empty()
        {
            cfg.maven_goals = v;
        }
        if let Some(v) = host::setting_string("mavenExtraArgs") {
            cfg.maven_extra_args = v;
        }
        if let Some(v) = host::setting_string("customCommand") {
            cfg.custom_command = v;
        }
        if let Some(v) = host::setting_string("javaHome") {
            cfg.java_home = v;
        }
        if let Some(v) = host::setting_bool("includeWarnings") {
            cfg.include_warnings = v;
        }
        cfg
    }

    fn clear_all_diagnostics(&mut self) -> Result<usize, Error> {
        let lang = Lang::current();
        self.load_published_paths();
        let count = self.published_paths.len();
        let paths: Vec<String> = self.published_paths.iter().cloned().collect();
        for path in paths {
            let _ = host::publish_diagnostics(&path, &[]);
        }
        self.published_paths.clear();
        self.save_published_paths();
        Self::set_status(lang.status_idle_text(), lang.status_idle_tooltip());
        Ok(count)
    }

    fn clear_diagnostics_under(&mut self, root_prefix: &str) {
        self.load_published_paths();
        let prefix = root_prefix.trim_end_matches('/');
        let to_clear: Vec<String> = self
            .published_paths
            .iter()
            .filter(|p| p.as_str() == prefix || p.starts_with(&format!("{prefix}/")))
            .cloned()
            .collect();
        for path in &to_clear {
            let _ = host::publish_diagnostics(path, &[]);
            self.published_paths.remove(path);
        }
        self.save_published_paths();
    }

    fn publish_grouped(
        &mut self,
        grouped: BTreeMap<String, Vec<Diagnostic>>,
    ) -> (usize, usize) {
        let mut error_count = 0usize;
        let mut file_count = 0usize;
        for (path, diags) in grouped {
            if diags.is_empty() {
                continue;
            }
            error_count += diags.iter().filter(|d| d.severity == Severity::Error).count();
            if host::publish_diagnostics(&path, &diags).is_ok() {
                file_count += 1;
                self.published_paths.insert(path);
            }
        }
        self.save_published_paths();
        (error_count, file_count)
    }

    fn set_status(text: &str, tooltip: &str) {
        host::set_status_item(
            STATUS_ITEM_ID,
            &StatusItem {
                text: text.to_owned(),
                tooltip: Some(tooltip.to_owned()),
                command: Some("check-current".to_owned()),
            },
        );
    }

    fn run_build_in_dir(
        project: &Project,
        project_dir: &str,
        tool: &DetectedTool,
        config: &BuildConfig,
        task: &host::Task,
    ) -> Result<(Option<i32>, String), Error> {
        let script = build_shell_script(project_dir, tool, config);
        let _ = host::output_append(OUTPUT_CHANNEL, &format!("\n$ {script}\n"));

        let cmd = host::Command::new("sh").args(["-c", &script]);
        let child = host::start(&cmd, Some(project))?;

        let mut combined = String::new();
        let exit_status = loop {
            if task.is_cancelled() {
                let _ = child.kill();
                return Err(Error::Cancelled);
            }
            let chunk = child.wait(400)?;
            if !chunk.stdout.is_empty() {
                let _ = host::output_append(OUTPUT_CHANNEL, &chunk.stdout);
                combined.push_str(&chunk.stdout);
            }
            if !chunk.stderr.is_empty() {
                let _ = host::output_append(OUTPUT_CHANNEL, &chunk.stderr);
                combined.push_str(&chunk.stderr);
            }
            if let Some(code) = chunk.status {
                while let Ok(tail) = child.poll(65536) {
                    if !tail.stdout.is_empty() {
                        let _ = host::output_append(OUTPUT_CHANNEL, &tail.stdout);
                        combined.push_str(&tail.stdout);
                    }
                    if !tail.stderr.is_empty() {
                        let _ = host::output_append(OUTPUT_CHANNEL, &tail.stderr);
                        combined.push_str(&tail.stderr);
                    }
                    if tail.stdout.is_empty() && tail.stderr.is_empty() {
                        break;
                    }
                }
                break Some(code);
            }
        };

        Ok((exit_status, combined))
    }

    fn check_single_project(&mut self, ctx: &Invocation) -> Result<Option<String>, Error> {
        let lang = Lang::current();
        let project = ctx
            .project()
            .ok_or_else(|| Error::Invalid(lang.no_open_project().to_owned()))?;
        let ws_root = project.root()?;
        let active_file = ctx
            .editor()
            .map(|e| e.path())
            .or_else(|| ctx.selected_paths().into_iter().next());

        let project_dir = find_nearest_project_root(&ws_root, active_file.as_deref(), |p| {
            project.exists(p).unwrap_or(false)
        });
        let config = Self::read_config();
        let Some(tool) = detect_tool(&project_dir, &config, |p| project.exists(p).unwrap_or(false))
        else {
            let msg = lang.no_build_tool_detected(&project_dir);
            host::notify(NotificationLevel::Warning, lang.title(), &msg);
            return Ok(Some(msg));
        };

        let short_name = project_dir.rsplit('/').next().unwrap_or(&project_dir);
        let task = host::begin_task(&lang.task_single_title(short_name), true);
        let compiling = lang.task_compiling(short_name);
        task.report(0, None, Some(&compiling));
        Self::set_status(lang.status_building_text(), &compiling);

        let (status, output) =
            Self::run_build_in_dir(&project, &project_dir, &tool, &config, &task)?;

        // Clear stale diagnostics from this project before publishing fresh ones.
        self.clear_diagnostics_under(&project_dir);
        let grouped = parse_build_output(&output, &project_dir, config.include_warnings);
        let (error_count, file_count) = self.publish_grouped(grouped);

        let summary = if error_count > 0 {
            let text = lang.status_errors_text(error_count);
            let tip = lang.single_errors_tooltip(error_count, file_count, short_name);
            Self::set_status(&text, &tip);
            host::notify(
                NotificationLevel::Warning,
                lang.title(),
                &lang.single_errors_notify(short_name, error_count, file_count),
            );
            lang.single_errors_summary(short_name, error_count, file_count)
        } else if status == Some(0) {
            Self::set_status(lang.status_ok_text(), &lang.single_ok_tooltip(short_name));
            host::notify(
                NotificationLevel::Info,
                lang.title(),
                &lang.single_ok_notify(short_name),
            );
            lang.single_ok_summary(short_name)
        } else {
            Self::set_status(
                lang.status_failed_text(),
                &lang.single_failed_tooltip(short_name),
            );
            host::notify(
                NotificationLevel::Error,
                lang.title(),
                &lang.single_failed_notify(short_name, status),
            );
            lang.single_failed_summary(short_name)
        };

        Ok(Some(summary))
    }

    fn check_all_projects(&mut self, ctx: &Invocation) -> Result<Option<String>, Error> {
        let lang = Lang::current();
        let project = ctx
            .project()
            .ok_or_else(|| Error::Invalid(lang.no_open_project().to_owned()))?;
        let ws_root = project.root()?;
        let config = Self::read_config();

        let mut marker_files = Vec::new();
        for glob in [
            "settings.gradle",
            "settings.gradle.kts",
            "pom.xml",
            "build.gradle",
            "build.gradle.kts",
            "*/settings.gradle",
            "*/settings.gradle.kts",
            "*/pom.xml",
            "*/build.gradle",
            "*/build.gradle.kts",
        ] {
            if let Ok(found) = project.find_files(glob, 256) {
                marker_files.extend(found);
            }
        }

        let mut roots = prune_to_top_level_roots(&marker_files);
        if roots.is_empty() {
            roots.push(ws_root.clone());
        }

        let total = roots.len() as u32;
        let task = host::begin_task(lang.task_all_title(), true);
        Self::set_status(
            lang.status_building_all_text(),
            &lang.task_checking_all_tooltip(total),
        );

        self.clear_all_diagnostics()?;

        let mut total_errors = 0usize;
        let mut total_files = 0usize;
        let mut failed_without_diagnostics = 0usize;

        for (idx, dir) in roots.iter().enumerate() {
            if task.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let name = dir.rsplit('/').next().unwrap_or(dir);
            task.report(
                idx as u32,
                Some(total),
                Some(&format!("({}/{}) {name}", idx + 1, total)),
            );

            let Some(tool) = detect_tool(dir, &config, |p| project.exists(p).unwrap_or(false))
            else {
                continue;
            };

            let (status, output) = Self::run_build_in_dir(&project, dir, &tool, &config, &task)?;
            let grouped = parse_build_output(&output, dir, config.include_warnings);
            let (errs, files) = self.publish_grouped(grouped);
            total_errors += errs;
            total_files += files;
            if errs == 0 && status != Some(0) {
                failed_without_diagnostics += 1;
            }
        }

        task.report(total, Some(total), Some(lang.task_done()));

        let summary = if total_errors > 0 {
            Self::set_status(
                &lang.status_errors_text(total_errors),
                &lang.all_errors_tooltip(total_errors, total_files, total),
            );
            host::notify(
                NotificationLevel::Warning,
                lang.title(),
                &lang.all_errors_notify(total, total_errors, total_files),
            );
            lang.all_errors_summary(total_errors, total_files)
        } else if failed_without_diagnostics > 0 {
            Self::set_status(lang.status_failed_text(), lang.all_failed_tooltip());
            host::notify(
                NotificationLevel::Error,
                lang.title(),
                &lang.all_failed_notify(failed_without_diagnostics),
            );
            lang.all_failed_summary(failed_without_diagnostics)
        } else {
            Self::set_status(lang.status_ok_text(), &lang.all_ok_tooltip(total));
            host::notify(
                NotificationLevel::Info,
                lang.title(),
                &lang.all_ok_notify(total),
            );
            lang.all_ok_summary(total)
        };

        Ok(Some(summary))
    }
}

impl Plugin for BuildDiagnosticsPlugin {
    fn activate(&mut self, _ctx: &openidea_plugin::Context) -> Result<(), Error> {
        self.load_published_paths();
        Ok(())
    }

    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        match id {
            "check-current" => self.check_single_project(ctx),
            "check-all" => self.check_all_projects(ctx),
            "clear" => {
                let lang = Lang::current();
                let cleared = self.clear_all_diagnostics()?;
                let msg = lang.cleared_notify(cleared);
                host::notify(NotificationLevel::Info, lang.title(), &msg);
                Ok(Some(msg))
            }
            _ => Err(Error::NotFound(format!("unknown command: {id}"))),
        }
    }
}

register_plugin!(BuildDiagnosticsPlugin);
