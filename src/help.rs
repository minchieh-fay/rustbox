use std::path::{Path, PathBuf};

/// 解析 URL 中的百分号编码和加号编码。
pub fn help_url_decode(value: &str) -> Result<String, String> {
    // step.1 将查询字符串中的 ASCII 编码还原为原始字节。
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => decoded.push(b' '),
            b'%' if index + 2 < bytes.len() => {
                let high = hex_value(bytes[index + 1])?;
                let low = hex_value(bytes[index + 2])?;
                decoded.push(high * 16 + low);
                index += 2;
            }
            b'%' => return Err("无效的 URL 编码".to_string()),
            byte => decoded.push(byte),
        }
        index += 1;
    }
    String::from_utf8(decoded).map_err(|_| "URL 参数不是有效的 UTF-8".to_string())
}

fn hex_value(byte: u8) -> Result<u8, String> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err("无效的 URL 编码".to_string()),
    }
}

/// 将请求路径安全地映射到配置的 bin 目录，并阻止目录穿越。
pub fn help_resolve_program(bin_dir: &Path, request_path: &str) -> Result<PathBuf, String> {
    // step.1 拒绝空路径、特殊目录和目录穿越片段。
    let relative = request_path.trim_start_matches('/');
    if relative.is_empty() || relative.split('/').any(|part| part.is_empty() || part == "." || part == "..") {
        return Err("程序路径无效".to_string());
    }
    let candidate = bin_dir.join(relative);
    // step.2 规范化目录和目标文件，确保目标位于 bin 目录内。
    let canonical_bin = bin_dir
        .canonicalize()
        .map_err(|_| "程序目录不存在".to_string())?;
    let canonical_program = candidate
        .canonicalize()
        .map_err(|_| "程序不存在".to_string())?;
    if !canonical_program.starts_with(&canonical_bin) {
        return Err("程序路径超出 bin 目录".to_string());
    }
    if !canonical_program.is_file() {
        return Err("目标不是文件".to_string());
    }
    Ok(canonical_program)
}

/// 根据程序扩展名选择解释器，未匹配时直接执行文件。
pub fn help_command_for(program: &Path, args: &[String]) -> (String, Vec<String>) {
    // step.1 根据扩展名确定解释器并构造完整参数列表。
    let extension = program.extension().and_then(|value| value.to_str());
    let mut command_args = Vec::with_capacity(args.len() + 1);
    match extension {
        Some("sh") => {
            command_args.push(program.to_string_lossy().into_owned());
            command_args.extend(args.iter().cloned());
            ("bash".to_string(), command_args)
        }
        Some("ts") | Some("js") | Some("mjs") => {
            command_args.push(program.to_string_lossy().into_owned());
            command_args.extend(args.iter().cloned());
            ("bun".to_string(), command_args)
        }
        Some("py") => {
            command_args.push(program.to_string_lossy().into_owned());
            command_args.extend(args.iter().cloned());
            ("python3".to_string(), command_args)
        }
        _ => {
            command_args.extend(args.iter().cloned());
            (program.to_string_lossy().into_owned(), command_args)
        }
    }
}

/// 将命令输出编码成 HTTP 响应正文，并保留标准错误信息。
pub fn help_join_output(stdout: &[u8], stderr: &[u8]) -> Vec<u8> {
    let mut body = stdout.to_vec();
    if !stderr.is_empty() {
        if !body.is_empty() && !body.ends_with(b"\n") {
            body.push(b'\n');
        }
        body.extend_from_slice(b"[stderr]\n");
        body.extend_from_slice(stderr);
    }
    body
}
