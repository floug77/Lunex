
use crate::minecraft::manifest::{
    rules_allow, ArgumentValue, OneOrMany, ResolvedVersion,
};
use std::collections::HashMap;

pub fn substitute(template: &str, vars: &HashMap<String, String>) -> String {
    let mut result = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("${") {
        result.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find('}') {
            let key = &after[..end];
            if let Some(value) = vars.get(key) {
                result.push_str(value);
            } else {
                result.push_str("${");
                result.push_str(key);
                result.push('}');
            }
            rest = &after[end + 1..];
        } else {
            result.push_str(&rest[start..]);
            rest = "";
        }
    }
    result.push_str(rest);
    result
}

pub fn collect_arguments(
    list: &[ArgumentValue],
    features: &HashMap<String, bool>,
) -> Vec<String> {
    let mut result = Vec::new();
    for argument in list {
        match argument {
            ArgumentValue::Plain(value) => result.push(value.clone()),
            ArgumentValue::Conditional { rules, value } => {
                if rules_allow(rules, features) {
                    match value {
                        OneOrMany::One(value) => result.push(value.clone()),
                        OneOrMany::Many(values) => result.extend(values.clone()),
                    }
                }
            }
        }
    }
    result
}

pub fn build_jvm_arguments(
    resolved: &ResolvedVersion,
    vars: &HashMap<String, String>,
    features: &HashMap<String, bool>,
    memory_min_mb: u32,
    memory_max_mb: u32,
    custom_args: &[String],
) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    args.push(format!("-Xms{memory_min_mb}M"));
    args.push(format!("-Xmx{memory_max_mb}M"));

    let version_args = collect_arguments(&resolved.arguments.jvm, features);
    let mut has_classpath = false;
    let mut has_library_path = false;
    for arg in version_args {
        if arg == "-cp" || arg == "-classpath" {
            has_classpath = true;
        }
        if arg.starts_with("-Djava.library.path") {
            has_library_path = true;
        }
        args.push(substitute(&arg, vars));
    }

    if !has_library_path {
        if let Some(natives) = vars.get("natives_directory") {
            args.push(format!("-Djava.library.path={natives}"));
        }
    }
    if !has_classpath {
        args.push("-cp".into());
        args.push(vars.get("classpath").cloned().unwrap_or_default());
    }

    args.push("-Dminecraft.launcher.brand=Lunex".into());
    args.push(format!(
        "-Dminecraft.launcher.version={}",
        env!("CARGO_PKG_VERSION")
    ));

    args.extend(custom_args.iter().cloned());
    args
}

pub fn build_game_arguments(
    resolved: &ResolvedVersion,
    vars: &HashMap<String, String>,
    features: &HashMap<String, bool>,
) -> Vec<String> {
    let raw = if resolved.arguments.game.is_empty() {
        resolved
            .minecraft_arguments
            .clone()
            .map(|legacy| split_args(&legacy))
            .unwrap_or_default()
    } else {
        collect_arguments(&resolved.arguments.game, features)
    };
    raw.into_iter()
        .map(|arg| substitute(&arg, vars))
        .filter(|arg| !arg.is_empty())
        .collect()
}

pub fn split_args(input: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' | '\'' if quote.is_none() => quote = Some(ch),
            c if Some(c) == quote => quote = None,
            '\\' => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            c if c.is_whitespace() && quote.is_none() => {
                if !current.is_empty() {
                    result.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}

pub fn feature_map(custom_resolution: bool) -> HashMap<String, bool> {
    let mut features = HashMap::new();
    features.insert("has_custom_resolution".to_string(), custom_resolution);
    features.insert("is_demo_user".to_string(), false);
    features.insert("has_quick_plays_support".to_string(), false);
    features.insert("is_quick_play_singleplayer".to_string(), false);
    features.insert("is_quick_play_multiplayer".to_string(), false);
    features.insert("is_quick_play_realms".to_string(), false);
    features
}
