// 禁止 release 构建弹出控制台窗口（Windows 语义；Linux 下无操作，保持模板一致）。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    lavcode_gui_lib::run();
}
