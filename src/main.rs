mod help;

use axum::{
    body::Body,
    extract::{Path, RawQuery, State},
    http::{header::CONTENT_TYPE, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use serde::Deserialize;
use std::{env, fs, path::{Path as FsPath, PathBuf}, sync::Arc};

/// 保存 HTTP 服务监听和程序目录配置。
#[derive(Clone, Deserialize)]
struct ConfigFile {
    #[serde(default = "default_port")]
    port: u16,
    #[serde(default = "default_bin")]
    bin: PathBuf,
}

/// 提供运行时共享的服务配置。
#[derive(Clone)]
struct AppState { bin_dir: PathBuf }

/// 返回默认监听端口。
fn default_port() -> u16 { 80 }

/// 返回默认程序目录。
fn default_bin() -> PathBuf { PathBuf::from("./bin") }

/// 加载 TOML、环境变量和命令行配置。
fn load_config() -> Result<ConfigFile, String> {
    // step.1 读取 TOML 配置文件，不存在时使用默认配置。
    let mut config = match fs::read_to_string("config.toml") {
        Ok(content) => toml::from_str(&content).map_err(|e| format!("解析 config.toml 失败: {e}"))?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => ConfigFile { port: default_port(), bin: default_bin() },
        Err(error) => return Err(format!("读取 config.toml 失败: {error}")),
    };
    // step.2 用环境变量和命令行参数覆盖配置文件。
    if let Ok(value) = env::var("RUSTBOX_PORT") { config.port = value.parse().map_err(|_| "RUSTBOX_PORT 无效".to_string())?; }
    if let Ok(value) = env::var("RUSTBOX_BIN") { config.bin = PathBuf::from(value); }
    for argument in env::args().skip(1) {
        if let Some(value) = argument.strip_prefix("--port=") { config.port = value.parse().map_err(|_| "--port 无效".to_string())?; }
        else if let Some(value) = argument.strip_prefix("--bin=") { config.bin = PathBuf::from(value); }
    }
    if config.port == 0 { return Err("端口不能为 0".to_string()); }
    Ok(config)
}

/// 启动 Axum HTTP 服务并注册所有路由。
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = load_config()?;
    let address = format!("0.0.0.0:{}", config.port);
    let router = Router::new()
        .route("/api", get(api_placeholder)).route("/api/", get(api_placeholder))
        .route("/api-run/*program", get(run_program)).route("/api-bin/*program", get(run_program))
        .with_state(Arc::new(AppState { bin_dir: config.bin }));
    let listener = tokio::net::TcpListener::bind(&address).await?;
    eprintln!("rustbox listening on {address}");
    axum::serve(listener, router).await?;
    Ok(())
}

/// 提供未来自定义 API 的预留入口。
async fn api_placeholder() -> impl IntoResponse { (StatusCode::NOT_IMPLEMENTED, "/api/ 预留接口尚未实现\n") }

/// 接收参数并在线程池中执行 bin 目录下的目标程序。
async fn run_program(
    State(state): State<Arc<AppState>>,
    Path(program): Path<String>,
    RawQuery(query): RawQuery,
) -> impl IntoResponse {
    // step.1 校验路径并解析重复 args 参数。
    // 调用辅助函数将 URI 路径安全映射到 bin 目录。
    let path = match help::help_url_decode(&program).and_then(|value| help::help_resolve_program(&state.bin_dir, &value)) {
        Ok(value) => value,
        Err(error) => return (StatusCode::NOT_FOUND, error).into_response(),
    };
    let args = match parse_arguments(query.as_deref().unwrap_or("")) {
        Ok(value) => value,
        Err(error) => return (StatusCode::BAD_REQUEST, error).into_response(),
    };
    // step.2 在线程池中执行外部命令，避免阻塞 Tokio 工作线程。
    let result = tokio::task::spawn_blocking(move || execute_program(path, args)).await;
    match result {
        Ok(Ok((status, body))) => {
            // 调用辅助函数声明文本响应，避免浏览器将程序输出当作文件下载。
            output_response(status, body)
        }
        Ok(Err(error)) => (StatusCode::INTERNAL_SERVER_ERROR, error).into_response(),
        Err(error) => (StatusCode::INTERNAL_SERVER_ERROR, format!("执行任务失败: {error}")).into_response(),
    }
}

/// 构造浏览器可直接显示的文本响应。
fn output_response(status: StatusCode, body: Vec<u8>) -> Response {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Body::from(body))
        .unwrap_or_else(|_| {
            (StatusCode::INTERNAL_SERVER_ERROR, "响应构造失败").into_response()
        })
}

/// 按查询串顺序提取所有 args 和 arg 参数值。
fn parse_arguments(query: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    for pair in query.split('&').filter(|item| !item.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = help::help_url_decode(key)?;
        if key == "args" || key == "arg" {
            // 调用辅助函数还原 URL 编码，确保参数按原文传入目标程序。
            args.push(help::help_url_decode(value)?);
        }
    }
    Ok(args)
}

/// 选择解释器执行程序，并合并标准输出和标准错误。
fn execute_program(program: PathBuf, args: Vec<String>) -> Result<(StatusCode, Vec<u8>), String> {
    // step.1 根据扩展名选择 shell、bun、python 或原生程序。
    // 调用辅助函数统一构造命令和参数。
    let (command, command_args) = help::help_command_for(&program, &args);
    let working_dir = program.parent().unwrap_or_else(|| FsPath::new("."));
    let output = std::process::Command::new(&command)
        .current_dir(working_dir)
        .args(&command_args)
        .output()
        .map_err(|error| format!("执行程序失败: {error}"))?;
    // step.2 将输出写入响应，并把非零退出码转换为 500。
    // 调用辅助函数保留标准错误，方便调用方定位脚本问题。
    let body = help::help_join_output(&output.stdout, &output.stderr);
    let status = if output.status.success() { StatusCode::OK } else { StatusCode::INTERNAL_SERVER_ERROR };
    Ok((status, body))
}
