//! Tauri 构建脚本。前端资源放在 crate 根目录的 dist/，随 exe 一起打包。

fn main() {
    tauri_build::build();
}
