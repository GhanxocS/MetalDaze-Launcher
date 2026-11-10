// Sin consola en las builds de producción de Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    metaldaze_launcher_lib::run()
}
