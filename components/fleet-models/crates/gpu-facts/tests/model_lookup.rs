//! Screen-scrape tests: finding the model in an environment
//! variable, an argument line, or an open file path, and walking
//! the process tree through rewritten titles using a fake /proc.

use gpu_facts::GpuProcess;
use gpu_facts::model_lookup::{Level, walk_model};

fn level(args: &str, ppid: Option<u32>) -> Level {
    declared(None, args, ppid)
}

fn declared(env: Option<&str>, args: &str, ppid: Option<u32>) -> Level {
    Level {
        env_model: env.map(str::to_owned),
        args: Some(args.to_owned()),
        model_file: None,
        ppid,
    }
}

fn from_file(path: &str, ppid: Option<u32>) -> Level {
    Level {
        env_model: None,
        args: None,
        model_file: Some(path.to_owned()),
        ppid,
    }
}

fn tree(levels: &[(u32, Level)]) -> impl Fn(u32) -> Option<Level> + '_ {
    let by_pid: std::collections::HashMap<u32, Level> = levels
        .iter()
        .map(|(pid, level)| (*pid, level.clone()))
        .collect();
    move |pid| by_pid.get(&pid).cloned()
}

#[test]
fn model_is_the_token_after_serve() {
    let args =
        "/venv/bin/python /venv/bin/vllm serve nvidia/Dory-4B-BF16 --host 127.0.0.1 --port 8000";
    assert_eq!(
        GpuProcess::model_from_args(args).as_deref(),
        Some("nvidia/Dory-4B-BF16")
    );
}

#[test]
fn model_after_the_model_flag() {
    assert_eq!(
        GpuProcess::model_from_args("python -m vllm --model qwen/qwen25-7b --port 8000").as_deref(),
        Some("qwen/qwen25-7b")
    );
    assert_eq!(
        GpuProcess::model_from_args("python serve --model=llama3-8b").as_deref(),
        Some("llama3-8b")
    );
}

#[test]
fn no_model_in_a_rewritten_title() {
    assert_eq!(GpuProcess::model_from_args("VLLM::EngineCore"), None);
    assert_eq!(GpuProcess::model_from_args(""), None);
}

#[test]
fn model_from_a_huggingface_cache_path() {
    let path = "/home/mike/.cache/huggingface/hub/models--Qwen--Qwen2.5-7B/snapshots/abc123/model.safetensors";
    assert_eq!(
        GpuProcess::model_from_path(path).as_deref(),
        Some("Qwen/Qwen2.5-7B")
    );
}

#[test]
fn model_from_a_loose_weights_file() {
    assert_eq!(
        GpuProcess::model_from_path("/work/models/dory2/model.safetensors").as_deref(),
        Some("dory2")
    );
    assert_eq!(
        GpuProcess::model_from_path("/work/models/tiny/tiny-4b.gguf").as_deref(),
        Some("tiny-4b")
    );
}

#[test]
fn ordinary_paths_name_nothing() {
    assert_eq!(GpuProcess::model_from_path("/usr/bin/vllm"), None);
    assert_eq!(GpuProcess::model_from_path("/tmp/fleetctl.err.log"), None);
}

#[test]
fn env_var_wins_over_the_rewritten_title() {
    let levels = [(2, declared(Some("dory2"), "VLLM::EngineCore", Some(1)))];
    assert_eq!(walk_model(2, 3, &tree(&levels)).as_deref(), Some("dory2"));
}

#[test]
fn env_var_on_the_parent_is_found_without_climbing_errors() {
    let levels = [
        (2, declared(Some("dory2"), "VLLM::EngineCore", Some(1))),
        (
            1,
            declared(None, "/venv/bin/vllm serve nvidia/Dory-4B-BF16", None),
        ),
    ];
    assert_eq!(walk_model(2, 3, &tree(&levels)).as_deref(), Some("dory2"));
}

#[test]
fn walk_finds_the_model_one_level_up() {
    // pid 2 is the rewritten engine core; its parent launched vllm.
    let levels = [
        (2, level("VLLM::EngineCore", Some(1))),
        (
            1,
            level("/venv/bin/vllm serve nvidia/Dory-4B-BF16 --port 8000", None),
        ),
    ];
    assert_eq!(
        walk_model(2, 3, &tree(&levels)).as_deref(),
        Some("nvidia/Dory-4B-BF16")
    );
}

#[test]
fn walk_takes_an_open_weights_file_over_a_title() {
    let levels = [
        (
            2,
            from_file(
                "/home/mike/.cache/huggingface/hub/models--Qwen--Qwen2.5-7B/snapshots/abc/model.safetensors",
                Some(1),
            ),
        ),
        (1, level("init", None)),
    ];
    assert_eq!(
        walk_model(2, 3, &tree(&levels)).as_deref(),
        Some("Qwen/Qwen2.5-7B")
    );
}

#[test]
fn walk_stops_after_the_hops_budget() {
    let levels = [
        (10, level("VLLM::EngineCore", Some(9))),
        (9, level("python -m some_wrapper", Some(8))),
        (8, level("init", None)),
    ];
    assert_eq!(
        walk_model(10, 1, &tree(&levels)),
        None,
        "never invents a model"
    );
}

#[test]
fn walk_survives_a_dead_process() {
    let levels = [];
    assert_eq!(walk_model(99, 3, &tree(&levels)), None);
}
