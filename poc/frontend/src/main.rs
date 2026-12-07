mod api;
mod app;

use app::App;

fn main() -> iced::Result {
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();

    iced::application(App::boot, App::update, App::view)
        .title("Rust Fullstack PoC — iced + Axum")
        .theme(App::theme)
        .style(App::style)
        .subscription(App::subscription)
        .centered()
        .run()
}
