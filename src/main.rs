use macroquad::prelude::*;

fn window_conf() -> Conf {
    Conf {
        window_title: "Ashenvale: Echoes of the Crown".to_owned(),
        window_width: 960,
        window_height: 540,
        high_dpi: true,
        fullscreen: false,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    loop {
        clear_background(Color::from_rgba(13, 18, 27, 255));

        let title = "ASHENVALE";
        let subtitle = "ECHOES OF THE CROWN";
        let title_size = 48.0;
        let title_dims = measure_text(title, None, title_size as u16, 1.0);
        draw_text(
            title,
            (screen_width() - title_dims.width) * 0.5,
            screen_height() * 0.46,
            title_size,
            Color::from_rgba(218, 210, 184, 255),
        );

        let subtitle_dims = measure_text(subtitle, None, 18, 1.0);
        draw_text(
            subtitle,
            (screen_width() - subtitle_dims.width) * 0.5,
            screen_height() * 0.46 + 34.0,
            18.0,
            Color::from_rgba(137, 157, 170, 255),
        );

        let status = "G0 FOUNDATION  |  ANDROID ARM64";
        let status_dims = measure_text(status, None, 14, 1.0);
        draw_text(
            status,
            (screen_width() - status_dims.width) * 0.5,
            screen_height() * 0.72,
            14.0,
            Color::from_rgba(111, 139, 130, 255),
        );

        next_frame().await;
    }
}
