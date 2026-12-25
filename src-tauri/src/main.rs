// No console window next to the app on Windows. Debug builds keep it for the log.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Talx starts itself a second time to listen in a separate process. That process must not
    // open windows or look for a running Talx, so this comes before everything else.
    talx_engine::run_worker_if_asked();
    talx::run();
}
