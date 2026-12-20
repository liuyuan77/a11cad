//! a11cad HTTP 服务入口。
//!
//! 把核心库的文档/实体能力以 REST 端点暴露，供 A11 工具链、脚本、
//! 其他服务通过 HTTP 调用。默认只监听 127.0.0.1，不对外网卡开放。
//!
//! 用法：
//!   a11cad-http                      监听 127.0.0.1:3030
//!   a11cad-http 127.0.0.1:8080       指定地址
//!   a11cad-http --help               显示帮助

use std::net::SocketAddr;

use a11cad::api;

const DEFAULT_ADDR: &str = "127.0.0.1:3030";

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("a11cad-http — a11cad 的 HTTP 接口服务\n");
        println!("用法: a11cad-http [地址]");
        println!("  a11cad-http                     监听 {DEFAULT_ADDR}");
        println!("  a11cad-http 127.0.0.1:8080      监听指定地址");
        println!("\n文档 id 为 a11-id 的 base64 字符串（也接受十进制串）；图元 index 为数组下标。");
        println!("\n端点概览:");
        println!("  GET  /api/version                     版本信息");
        println!("  GET  /api/application                应用状态与活动文档");
        println!("  GET  /api/documents                   文档列表");
        println!("  POST /api/documents                   新建文档");
        println!("  POST /api/documents/open              打开 DXF");
        println!("  POST /api/documents/saveall           保存全部");
        println!("  GET  /api/documents/{{id}}               文档详情");
        println!("  POST /api/documents/{{id}}/activate      设为活动文档");
        println!("  POST /api/documents/{{id}}/save          保存文档");
        println!("  POST /api/documents/{{id}}/saveas        另存为");
        println!("  GET  /api/documents/{{id}}/modelspace     图元列表");
        println!("  POST /api/documents/{{id}}/modelspace     添加图元");
        println!("  GET  /api/documents/{{id}}/modelspace/{{index}}  取图元");
        println!("  DEL  /api/documents/{{id}}/modelspace/{{index}}  删除图元");
        return;
    }

    let addr_str = args.first().map(String::as_str).unwrap_or(DEFAULT_ADDR);
    let addr: SocketAddr = addr_str.parse().unwrap_or_else(|e| {
        eprintln!("地址格式错误「{addr_str}」: {e}");
        eprintln!("示例: 127.0.0.1:3030");
        std::process::exit(2);
    });

    let app = api::router();
    println!("a11cad HTTP 服务已启动: http://{addr}");
    println!("按 Ctrl+C 停止。");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .unwrap_or_else(|e| {
            eprintln!("无法绑定 {addr}: {e}");
            std::process::exit(1);
        });

    axum::serve(listener, app).await.unwrap_or_else(|e| {
        eprintln!("服务异常退出: {e}");
        std::process::exit(1);
    });
}
